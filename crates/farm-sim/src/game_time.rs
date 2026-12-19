//! Game clock, calendar and the overnight pass (port of `GameTime.cs` / time.ts).
//!
//! Game clock & calendar (M2, made creator-configurable in M9). Ticks advance in-game minutes;
//! the `sleep` command (or a collapse) ends the day; the last day of a season rolls to the next
//! season; wrapping past the last season rolls the year. The nightly pass is where the world
//! "lives": crops grow, soil dries, nodes respawn, energy restores.
//!
//! A game's rules (#243, `settings.rules`) take that night apart: the date rolling over with the
//! night's work ([`roll_day`]) is separate from recovery, the collapse penalty, moving the
//! player and closing what was open ([`DayRoll`]). A game where sleep is optional rolls the date
//! at the day's end without a collapse; one without sleep runs its clock round the whole day and
//! rolls at midnight ([`end_day`]).
//!
//! All calendar math below is driven by a project's `settings.calendar` (seasons + their
//! lengths, plus festival days) rather than a hardcoded 4×28 layout. Every helper takes the
//! resolved [`CalendarConfig`] — usually `ctx.content.settings.calendar` — rather than a full
//! [`EngineContext`], so calendar math stays a pure, easily-testable function of calendar + day.

use crate::animals;
use crate::crafting;
use crate::effects::{message_levels, Effect};
use crate::engine_types::{Effects, EngineContext};
use crate::farming::{crops, growth, multi_tile};
use crate::hooks::{DayHookPayload, HookEvent, SeasonChangeHookPayload, WeatherRollHookPayload, YearStartHookPayload};
use crate::messages;
use crate::quests;
use crate::rng::Rng;
use crate::schema::{
    classic_calendar_seasons, soil_states, CalendarConfig, CalendarFestival, CalendarSeason, ClockState, Crop,
    CropDefinition, GameContent, GameState, NodeTypeDefinition, Tile, TileNode, TimeConfig,
};
use crate::units;
use crate::weather;
use indexmap::IndexMap;
use std::sync::LazyLock;

/// TS `SleepOptions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SleepOptions {
    pub collapsed: bool,
}

/// The classic four-season fallback, built once so lookups can hand out references to it with
/// the calendar's lifetime.
static CLASSIC_SEASONS: LazyLock<Vec<CalendarSeason>> = LazyLock::new(classic_calendar_seasons);

/// [`calendar_seasons`] as borrowed entries: the project's positive-length seasons, or the
/// classic fallback. A season id the calendar repeats counts once, at its first place (Problems
/// reports it as `calendar.duplicateSeason`): stepping by id could otherwise never reach the
/// seasons after the repeat.
fn effective_seasons(calendar: &CalendarConfig) -> Vec<&CalendarSeason> {
    let mut seasons: Vec<&CalendarSeason> = Vec::with_capacity(calendar.seasons.len());
    for season in &calendar.seasons {
        if season.days > 0 && !seasons.iter().any(|seen| seen.id == season.id) {
            seasons.push(season);
        }
    }
    if seasons.is_empty() {
        CLASSIC_SEASONS.iter().collect()
    } else {
        seasons
    }
}

/// Effective season list: the project's calendar, or the classic four-season/28-day fallback
/// when it's empty or every season has a non-positive length (a repeated id counts once).
pub fn calendar_seasons(calendar: &CalendarConfig) -> Vec<CalendarSeason> {
    effective_seasons(calendar).into_iter().cloned().collect()
}

fn calendar_year_length(seasons: &[&CalendarSeason]) -> i64 {
    seasons.iter().map(|season| i64::from(season.days)).sum()
}

/// Look up a calendar season by id (searches the effective, fallback-safe list).
pub fn season_by_id<'a>(calendar: &'a CalendarConfig, id: &str) -> Option<&'a CalendarSeason> {
    effective_seasons(calendar).into_iter().find(|season| season.id == id)
}

/// A place in the calendar: a season and a day within it (TS `CalendarPosition`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CalendarDate<'a> {
    pub season: &'a CalendarSeason,
    /// Index of `season` in the effective season list ([`calendar_seasons`]).
    pub season_index: usize,
    /// 1-based day within `season`.
    pub day_of_season: u32,
}

/// Resolve an absolute (1-based) day to its season + day-of-season, honoring each season's own
/// length via cumulative offsets. This is the calendar of a game that started on day 1 of the
/// first season; the running clock carries its own place ([`clock_date`]).
fn position_for_day(calendar: &CalendarConfig, absolute_day: u32) -> CalendarDate<'_> {
    let seasons = effective_seasons(calendar);
    let year_length = calendar_year_length(&seasons);
    let day_in_year = (i64::from(absolute_day) - 1).rem_euclid(year_length);
    let mut remaining = day_in_year;
    for (i, season) in seasons.iter().enumerate() {
        let days = i64::from(season.days);
        if remaining < days {
            // remaining < days ≤ u32::MAX
            return CalendarDate { season, season_index: i, day_of_season: remaining as u32 + 1 };
        }
        remaining -= days;
    }
    // Unreachable when yearLength = sum(seasons.days), kept for type safety. The effective
    // list is never empty (the classic fallback has four seasons).
    let last_index = seasons.len() - 1;
    let last = seasons[last_index];
    CalendarDate { season: last, season_index: last_index, day_of_season: last.days }
}

/// Where an absolute (1-based) day falls in a game that started on day 1 of the first season.
pub fn natural_date(calendar: &CalendarConfig, absolute_day: u32) -> CalendarDate<'_> {
    position_for_day(calendar, absolute_day)
}

/// The clock's place in the calendar: `clock.season` and `clock.day_of_season` (#23). A season
/// the calendar lacks counts as the first one (Problems warns about it); a day past the end of
/// a season that got shorter is its last day; a clock without a day of season (a save written
/// before the field existed) takes the absolute day's place in its season.
pub fn clock_date<'a>(calendar: &'a CalendarConfig, clock: &ClockState) -> CalendarDate<'a> {
    let seasons = effective_seasons(calendar);
    let season_index = seasons.iter().position(|season| season.id == clock.season).unwrap_or(0);
    let season = seasons[season_index];
    let day = if clock.day_of_season == 0 {
        position_for_day(calendar, clock.day).day_of_season
    } else {
        clock.day_of_season
    };
    CalendarDate { season, season_index, day_of_season: day.clamp(1, season.days) }
}

/// Stores [`clock_date`]'s day of season in the clock, so a clock read from a project or an
/// older save, or kept across a calendar change, names a day its season has. The season id
/// stays as it is.
pub fn reconcile_clock(calendar: &CalendarConfig, clock: &mut ClockState) {
    clock.day_of_season = clock_date(calendar, clock).day_of_season;
}

/// 1-based day within the current season for an absolute (1-based) day.
pub fn day_of_season(calendar: &CalendarConfig, absolute_day: u32) -> u32 {
    position_for_day(calendar, absolute_day).day_of_season
}

/// The season id of an absolute day, in a calendar that started on day 1 of the first season.
pub fn season_for_day(calendar: &CalendarConfig, absolute_day: u32) -> String {
    position_for_day(calendar, absolute_day).season.id.clone()
}

/// The festival configured for the given absolute day, if any, in the calendar of a game that
/// started on day 1 of the first season (the running game uses [`festival_today`]).
pub fn festival_on_day(calendar: &CalendarConfig, absolute_day: u32) -> Option<&CalendarFestival> {
    let position = position_for_day(calendar, absolute_day);
    festival_on(calendar, &position.season.id, position.day_of_season)
}

/// The weekday follows the absolute day across season and year boundaries.
pub fn weekday(calendar: &CalendarConfig, absolute_day: u32) -> Option<&crate::schema::CalendarWeekday> {
    let days = calendar.weekdays.as_ref()?;
    if days.is_empty() {
        return None;
    }
    let index = (u64::from(absolute_day.saturating_sub(1)) + u64::from(calendar.weekday_offset.unwrap_or(0)))
        % days.len() as u64;
    days.get(index as usize)
}

/// Localized weekday name, falling back to its authored name.
pub fn weekday_name(calendar: &CalendarConfig, absolute_day: u32, locale: &str) -> Option<String> {
    weekday(calendar, absolute_day)
        .map(|day| day.words.as_ref().and_then(|words| words.get(locale)).unwrap_or(&day.name).clone())
}

/// The festival on `day_of_season` of `season_id`, if any.
pub fn festival_on<'a>(
    calendar: &'a CalendarConfig,
    season_id: &str,
    day_of_season: u32,
) -> Option<&'a CalendarFestival> {
    calendar.festivals.iter().find(|festival| festival.season_id == season_id && festival.day == day_of_season)
}

/// Today's festival, if any.
pub fn festival_today<'a>(calendar: &'a CalendarConfig, clock: &ClockState) -> Option<&'a CalendarFestival> {
    let date = clock_date(calendar, clock);
    festival_on(calendar, &date.season.id, date.day_of_season)
}

/// The shortest day a project may configure: `dayEndMinute - dayStartMinute` (#24).
pub const MIN_DAY_WINDOW_MINUTES: u32 = 60;
/// The latest `dayEndMinute` the clock can reach: the clock counts micro-minutes in a `u32`,
/// so a later end would never come and the day would never end (#24). 4294 = 71:34.
pub const MAX_DAY_END_MINUTE: u32 = u32::MAX / units::MINUTE;
/// The fastest clock a project may configure, in in-game minutes per real second (a whole day
/// per second).
pub const MAX_MINUTES_PER_REAL_SECOND: u32 = units::MINUTES_PER_DAY;

static DEFAULT_TIME: LazyLock<TimeConfig> = LazyLock::new(TimeConfig::default);

/// Does `time` describe a day the clock can run through: it starts before it ends, lasts at
/// least [`MIN_DAY_WINDOW_MINUTES`], ends by [`MAX_DAY_END_MINUTE`], and the clock moves but at
/// most [`MAX_MINUTES_PER_REAL_SECOND`]? A start at or after the end collapsed the player on
/// every tick (#24).
pub fn is_valid_time_config(time: &TimeConfig) -> bool {
    let max_rate =
        u64::from(MAX_MINUTES_PER_REAL_SECOND) * u64::from(units::MINUTE) / u64::from(units::TICKS_PER_SECOND);
    time.day_start_minute < time.day_end_minute
        && time.day_end_minute - time.day_start_minute >= MIN_DAY_WINDOW_MINUTES
        && time.day_end_minute <= MAX_DAY_END_MINUTE
        && time.minutes_per_real_second > 0
        && u64::from(time.minutes_per_real_second) <= max_rate
}

/// The time settings the engine runs: `time`, or the defaults when [`is_valid_time_config`]
/// rejects it. Settings resolution already replaces an invalid time section; this guards
/// content that skipped it (a hand-edited cartridge or content JSON).
pub fn time_config(time: &TimeConfig) -> &TimeConfig {
    if is_valid_time_config(time) {
        time
    } else {
        &DEFAULT_TIME
    }
}

/// Format a time of day (micro-minutes) as a clock string, e.g. 810 minutes → "1:30 PM".
pub fn format_time_of_day(time_minutes: u32) -> String {
    format_time_of_day_in(units::MINUTES_PER_DAY, time_minutes)
}

/// [`format_time_of_day`] in a day of `day_minutes` minutes (M1): a 24-hour day reads "1:30 PM",
/// any other length counts its hours from 0 ("27:15" in a 30-hour day).
pub fn format_time_of_day_in(day_minutes: u32, time_minutes: u32) -> String {
    if day_minutes != units::MINUTES_PER_DAY {
        let total = units::whole_minute(time_minutes) % day_minutes.max(1);
        return format!("{}:{:0>2}", total / 60, total % 60);
    }
    let total = units::whole_minute(time_minutes) % units::MINUTES_PER_DAY;
    let hours24 = total / 60;
    let minutes = total % 60;
    let suffix = if hours24 < 12 { "AM" } else { "PM" };
    let hours12 = if hours24.is_multiple_of(12) { 12 } else { hours24 % 12 };
    format!("{hours12}:{minutes:0>2} {suffix}")
}

/// What a rolling date does to the player besides the night's work (#243).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recovery {
    /// A night's sleep: full energy and health.
    Sleep,
    /// A collapse: the money penalty, part of the energy, full health, and the wake spot when
    /// the game has one.
    Collapse,
    /// Nobody slept: this many thousandths of the player's energy return (health with all of it).
    Fraction(u32),
}

/// How a date rolls over (#243): the night's work always runs; the rest is selectable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayRoll {
    pub recovery: Recovery,
    /// The player went to bed or fell: an open dialogue, shop, minigame, storage or cutscene ends.
    pub interrupts: bool,
    /// The time of day the clock keeps (a continuous day carries what ran past midnight);
    /// `None`: the new day starts at `dayStartMinute`.
    pub carry: Option<u32>,
}

/// The overnight pass: advances the clock, weather, crops, animals, machines, NPC schedules.
///
/// End the day: nightly world pass + calendar roll + energy restore.
/// Emits onDayEnd / onSeasonChange / onYearStart / onDayStart hooks.
pub fn perform_sleep(ctx: &EngineContext, state: &mut GameState, options: SleepOptions) -> Effects {
    let recovery = if options.collapsed { Recovery::Collapse } else { Recovery::Sleep };
    roll_day(ctx, state, DayRoll { recovery, interrupts: true, carry: None })
}

/// The `sleep` command: a night's sleep, where the game has sleep (#243).
pub fn handle_sleep(ctx: &EngineContext, state: &mut GameState) -> Effects {
    if !crate::schema::Rules::of(&ctx.content.settings).can_sleep {
        return vec![Effect::say(message_levels::INFO, &messages::NO_SLEEP)];
    }
    perform_sleep(ctx, state, SleepOptions { collapsed: false })
}

/// The clock reached the end of what a day holds (#243): a collapse where the day's end
/// collapses, else the date rolls over under the player, who carries on. A continuous game
/// keeps the time that ran past midnight.
pub fn end_day(ctx: &EngineContext, state: &mut GameState) -> Effects {
    let rules = crate::schema::Rules::of(&ctx.content.settings);
    if rules.day_end_collapses {
        return perform_sleep(ctx, state, SleepOptions { collapsed: true });
    }
    let carry = rules.continuous.then(|| {
        let day = time_config(&ctx.content.settings.time).minutes_per_day().saturating_mul(units::MINUTE);
        state.clock.time_minutes.saturating_sub(day).min(day.saturating_sub(1))
    });
    roll_day(ctx, state, DayRoll { recovery: Recovery::Fraction(rules.rollover_energy), interrupts: false, carry })
}

/// Where the clock stops and [`end_day`] runs, in micro-minutes: `dayEndMinute`, or midnight
/// (the length of the day) in a continuous game.
pub fn day_end_micro(ctx: &EngineContext) -> u64 {
    let time = time_config(&ctx.content.settings.time);
    let minute = if crate::schema::Rules::of(&ctx.content.settings).continuous {
        time.minutes_per_day()
    } else {
        time.day_end_minute
    };
    u64::from(minute) * u64::from(units::MINUTE)
}

/// The minutes of the day the clock may stand at, as `(first, last)`: the day window, or the
/// whole day in a continuous game (#243). Debug tools keep the clock inside it.
pub fn clock_window(ctx: &EngineContext) -> (u32, u32) {
    let time = time_config(&ctx.content.settings.time);
    if crate::schema::Rules::of(&ctx.content.settings).continuous {
        (0, time.minutes_per_day())
    } else {
        (time.day_start_minute, time.day_end_minute.max(time.day_start_minute))
    }
}

/// The date rolls over (#243): the night's work (the world pass, the calendar, weather, shops,
/// schedules, animals, machines, shipping, building, the morning's mail and events), then what
/// `roll` selects: recovery, the collapse penalty and wake spot, closing what was open, and the
/// time of day the new date starts at.
pub fn roll_day(ctx: &EngineContext, state: &mut GameState, roll: DayRoll) -> Effects {
    let mut effects = crate::festivals::finish_day(ctx, state);
    let settings = &ctx.content.settings;
    let previous_day = state.clock.day;
    let previous_season = state.clock.season.clone();
    let previous_year = state.clock.year;
    let previous_weather_id = state.clock.weather_id.clone();

    ctx.emit(HookEvent::DayEnd(DayHookPayload {
        day: previous_day,
        season: previous_season.clone(),
        year: previous_year,
    }));

    let next = next_date(&settings.calendar, &state.clock);

    // Roll the new day's weather with the seeded RNG (M4). Its effects (rain watering, storm
    // damage) apply while the world pass runs below.
    let mut rng = Rng::new(state.rng.clone());
    let new_weather_id = roll_next_weather(ctx, state, &next, &mut rng);
    let weather_def = ctx.content.weather.types.iter().find(|weather_type| weather_type.id == new_weather_id);
    let night = NightWeather {
        crop_damage_chance: weather_def.map_or(0, |def| def.crop_damage_chance),
        waters_outdoor_soil: weather_def.is_some_and(|def| def.waters_outdoor_soil),
    };

    // The hours a night skips (bed or collapse to the morning) pass for the game's properties
    // too (#244); a date that rolls over under a running clock skips none.
    if roll.carry.is_none() {
        // From now to the next day's start: a whole day for a player who goes to bed the
        // minute they got up, nothing when the day's end is the next day's start.
        let time = time_config(&settings.time);
        let day = time.minutes_per_day();
        let awake = units::whole_minute(state.clock.time_minutes).saturating_sub(time.day_start_minute);
        let skipped = day.saturating_sub(awake);
        effects.extend(crate::properties::advance_skipped(ctx, state, skipped));
    }

    // Multi-tile crops grow and fall as one (watered together; a storm takes the whole crop).
    let multi_tile_crops = multi_tile::before_night(state);
    // What scarecrows and sprinklers cover tonight (M5).
    let cover = crate::objects::AreaCover::of(ctx, state);
    let growth_rulings = decide_growth(ctx, state, &next, &new_weather_id);
    night_world_pass(ctx, state, &next, night, &cover, &growth_rulings, &mut rng);
    multi_tile::after_night(state, &multi_tile_crops);

    state.player.buffs.retain(|buff| buff.definition.persists_after_sleep);
    let (energy, money) = wake_energy_and_money(ctx, state, roll.recovery, &mut effects);

    state.clock.day = next.day;
    state.clock.season = next.season.clone();
    state.clock.day_of_season = next.day_of_season;
    state.clock.year = next.year;
    state.clock.time_minutes =
        roll.carry.unwrap_or_else(|| units::minutes(time_config(&settings.time).day_start_minute));
    state.clock.weather_id = new_weather_id.clone();
    // Sprinklers water the morning's soil (M5).
    if !cover.is_empty() {
        crate::objects::water_areas(ctx, state, &cover);
    }
    state.player.energy = energy;
    state.player.money = money;
    state.rng = rng.state;
    if roll.interrupts {
        state.dialogue = None;
        state.shop = None;
        state.minigame = None;
        state.storage = None;
        crate::cutscenes::stop(state);
    }
    state.shop_purchases_today = IndexMap::new();
    crate::commerce::expire_sales(ctx, state);
    crate::npcs::npc_movement::select_schedules(ctx, state);

    // Animals: age, mood, product rolls (M4c). Machines finish overnight jobs automatically
    // since completion is an absolute-minute comparison (M4a).
    animals::advance_animals_nightly(ctx, state);
    crafting::settle_machines(ctx, state);
    crate::fishing::produce_overnight(ctx, state);
    // The shipping bins are emptied and paid for (M6), the building work goes on and animals
    // in buildings with room may have young (M5), health fills and the monsters come back (M7).
    effects.extend(crate::goals::ship_overnight(ctx, state));
    effects.extend(crate::buildings::advance_construction(ctx, state));
    effects.extend(animals::breed_overnight(ctx, state));
    // Health fills with a night's rest (or a rollover that gives all the energy back).
    if !matches!(roll.recovery, Recovery::Fraction(fraction) if fraction < units::MILLI_ONE) {
        crate::combat::restore_overnight(ctx, state);
    }
    if roll.recovery == Recovery::Collapse {
        effects.extend(wake_after_collapse(ctx, state));
    }
    crate::combat::spawn_scenes(ctx, state);
    crate::foraging::morning(ctx, state);
    effects.extend(quests::after_step(ctx, state));
    effects.extend(quests::restart_repeatable_quests(ctx, state));

    if let Some(weather_def) = weather_def {
        if new_weather_id != previous_weather_id {
            effects.push(Effect::say(message_levels::INFO, messages::WEATHER_TODAY.with(&[&weather_def.name])));
        }
    }
    announce_new_day(ctx, &next, &previous_season, previous_year, &mut effects);
    // Plugin entities hear the morning right after `onDayStart` (#238).
    crate::plugin_world::day_started(ctx, state);
    // Relationships (M4), the morning's post (M6), then the morning's events (M3).
    effects.extend(crate::relationships::morning(ctx, state, previous_day));
    effects.extend(crate::mail::deliver_morning(ctx, state));
    effects.extend(crate::events::fire_trigger(
        ctx,
        state,
        &crate::events::Trigger::about(crate::schema::event_triggers::DAY_START, &[]),
    ));
    // `time` events at the start minute: the day begins with the clock standing there, which
    // no step of the clock crosses. A carried-on clock reaches its minutes by stepping.
    if roll.carry.is_none() {
        let start = state.clock.time_minutes;
        effects.extend(crate::events::fire_trigger(
            ctx,
            state,
            &crate::events::Trigger {
                kind: crate::schema::event_triggers::TIME,
                span: Some((start, start)),
                ..crate::events::Trigger::default()
            },
        ));
    }
    effects
}

/// The date the night rolls the clock to.
struct NextDate {
    day: u32,
    season: String,
    /// Index of `season` in the effective season list.
    season_index: usize,
    day_of_season: u32,
    year: u32,
}

/// Tomorrow. The calendar steps from the clock's own season and day of season (#23), so a game
/// may start in any season and every season lasts its configured length; the absolute day only
/// counts days.
fn next_date(calendar: &CalendarConfig, clock: &ClockState) -> NextDate {
    let seasons = effective_seasons(calendar);
    let today = clock_date(calendar, clock);
    let season_rolls = today.day_of_season >= today.season.days;
    let (season_index, day_of_season) = if season_rolls {
        ((today.season_index + 1) % seasons.len(), 1)
    } else {
        (today.season_index, today.day_of_season + 1)
    };
    let season = if season_rolls { seasons[season_index].id.clone() } else { clock.season.clone() };
    let year = if season_rolls && season_index == 0 { clock.year.saturating_add(1) } else { clock.year };
    NextDate { day: clock.day.saturating_add(1), season, season_index, day_of_season, year }
}

/// The new day's weather: the seeded roll for the new season (the current weather when the
/// game has no weather types), then the `onWeatherRoll` overrides.
fn roll_next_weather(ctx: &EngineContext, state: &GameState, next: &NextDate, rng: &mut Rng) -> String {
    let rolled_weather_id = if ctx.content.weather.types.is_empty() {
        state.clock.weather_id.clone()
    } else {
        weather::roll_weather(ctx, &next.season, rng)
    };
    // onWeatherRoll has reroll capability: a listener may return { weatherId } to override the
    // roll (last valid override wins; order is deterministic subscription order). The Rust bus
    // hands back the `weatherId` strings themselves (the host unwraps each listener's answer),
    // so `ReadWeatherIdOverride` reduces to the known-type check.
    let roll_responses =
        ctx.collect_weather_roll(WeatherRollHookPayload { weather_id: rolled_weather_id.clone(), day: next.day });
    let mut new_weather_id = rolled_weather_id;
    for response in &roll_responses {
        if let Some(weather_override) = read_weather_id_override(response) {
            if ctx.content.weather.types.iter().any(|weather_type| weather_type.id == weather_override) {
                new_weather_id = weather_override.to_owned();
            }
        }
    }
    decide_weather(ctx, state, next, new_weather_id)
}

/// The `weather` decision (#247): the game's code may name another of the game's weather types
/// before the night waters or damages anything with it.
fn decide_weather(ctx: &EngineContext, state: &GameState, next: &NextDate, rolled: String) -> String {
    use crate::decisions::{decide, decided, decision_names};
    if !decided(ctx, decision_names::WEATHER) {
        return rolled;
    }
    let proposal = serde_json::json!({
        "weatherId": rolled, "rolled": rolled, "day": next.day, "season": next.season, "year": next.year,
    });
    let answer = decide(
        ctx,
        state,
        decision_names::WEATHER,
        "",
        proposal,
        &["weatherId"],
        &|proposal, field, value| match value.as_str() {
            Some(id) if ctx.content.weather.types.iter().any(|weather_type| weather_type.id == id) => {
                proposal.insert(field.to_owned(), value.clone());
                Ok(())
            }
            _ => Err("it is not one of the game's weather types".to_owned()),
        },
    );
    answer.get("weatherId").and_then(serde_json::Value::as_str).map_or(rolled, str::to_owned)
}

/// What the `growth` decision (#247) said for one crop type in one scene tonight.
struct GrowthRuling {
    crop_type: String,
    grows: bool,
    withers: bool,
}

/// Ask the `growth` decision once for every crop type alive in each scene, before the night
/// touches a tile. Empty when no plugin answers it.
fn decide_growth(ctx: &EngineContext, state: &GameState, next: &NextDate, weather_id: &str) -> Vec<Vec<GrowthRuling>> {
    use crate::decisions::{accept_bool, decide, decided, decision_names};
    if !decided(ctx, decision_names::GROWTH) || !crate::schema::Rules::of(&ctx.content.settings).farming {
        return Vec::new();
    }
    state
        .world
        .scenes
        .iter()
        .map(|scene| {
            let mut types: Vec<&str> = Vec::new();
            for crop in scene.tiles.iter().flatten().filter_map(|tile| tile.crop.as_ref()) {
                if crop.withered != Some(true) && !types.contains(&crop.r#type.as_str()) {
                    types.push(&crop.r#type);
                }
            }
            types
                .into_iter()
                .filter_map(|crop_type| {
                    let definition = ctx.content.crops.get(crop_type)?;
                    let in_season = definition.seasons.contains(&next.season);
                    let withers = !in_season && !scene.is_all_seasons();
                    let proposal = serde_json::json!({
                        "cropType": crop_type, "sceneId": scene.id, "day": next.day, "season": next.season,
                        "weatherId": weather_id, "grows": true, "withers": withers,
                    });
                    let subject = format!("{crop_type}@{}", scene.id);
                    let answer = decide(
                        ctx,
                        state,
                        decision_names::GROWTH,
                        &subject,
                        proposal,
                        &["grows", "withers"],
                        &accept_bool,
                    );
                    let flag = |field: &str, default: bool| {
                        answer.get(field).and_then(serde_json::Value::as_bool).unwrap_or(default)
                    };
                    let ruling = GrowthRuling {
                        crop_type: crop_type.to_owned(),
                        grows: flag("grows", true),
                        withers: flag("withers", withers),
                    };
                    // Only what differs from the engine's own answer needs looking up per tile.
                    (!ruling.grows || ruling.withers != withers).then_some(ruling)
                })
                .collect()
        })
        .collect()
}

/// What the new day's weather does to outdoor tiles overnight.
#[derive(Clone, Copy)]
struct NightWeather {
    /// Chance that a storm destroys a live crop (a [`units::Probability`] threshold).
    crop_damage_chance: u64,
    /// Rain or a storm waters the soil.
    waters_outdoor_soil: bool,
}

/// The nightly world pass over every tile of every scene: storm damage, crop growth, soil
/// drying or rain, node respawns (the C# cloned every tile grid; the reducer edits the tiles in
/// place).
fn night_world_pass(
    ctx: &EngineContext,
    state: &mut GameState,
    next: &NextDate,
    night: NightWeather,
    cover: &crate::objects::AreaCover,
    growth_rulings: &[Vec<GrowthRuling>],
    rng: &mut Rng,
) {
    // Without farming (#243) the crops and soil on the map are scenery: nothing grows, dries,
    // withers or is eaten; nodes still come back.
    let farming = crate::schema::Rules::of(&ctx.content.settings).farming;
    let pest_chance = ctx.content.settings.farm.as_ref().map_or(0, |farm| farm.pest_chance);
    // Object.fromEntries: later duplicates win.
    let mut node_types: IndexMap<&str, &NodeTypeDefinition> = IndexMap::new();
    for def in &ctx.content.node_types {
        node_types.insert(def.id.as_str(), def);
    }

    let mut crop_types = CropTypes::new(&ctx.content, &next.season);
    let mut terrains = TerrainRules::new(ctx);
    let season_temperature = ctx
        .content
        .settings
        .calendar
        .seasons
        .iter()
        .find(|season| season.id == next.season)
        .and_then(|season| season.temperature);
    // What each scene's properties are tonight (#244), for the crops that need one in a range.
    let property_values: Vec<Vec<(&str, i64)>> = if ctx.content.properties.is_empty() {
        Vec::new()
    } else {
        state.world.scenes.iter().map(|scene| crate::properties::values_in_scene(&ctx.content, state, scene)).collect()
    };
    for (scene_index, scene) in state.world.scenes.iter_mut().enumerate() {
        // Crops whose growth requirements (M1) the scene does not meet tonight.
        let properties = property_values.get(scene_index).map_or(&[][..], Vec::as_slice);
        let unmet = growth::unmet_tiles(ctx, scene, season_temperature, properties);
        let rulings = growth_rulings.get(scene_index).map_or(&[][..], Vec::as_slice);
        // Weather stays outside indoor scenes (greenhouses, interiors, mine floors) and off
        // indoor terrain.
        let outdoor_scene = !scene.is_indoor();
        // A greenhouse (M5) grows every season's crops.
        let all_seasons = scene.is_all_seasons();
        for (y, row) in scene.tiles.iter_mut().enumerate() {
            for (x, tile) in row.iter_mut().enumerate() {
                if !farming {
                    respawn_node(tile, &node_types, next.day);
                    continue;
                }
                let outdoor = outdoor_scene && !terrains.indoor(tile);
                // A scarecrow's area (M5) is safe from storms and pests.
                let protected = !cover.is_empty() && cover.protects(&scene.id, x, y);
                // Storm damage rolls before growth (the storm hits overnight). The draw only
                // happens for a live crop under damaging weather (short-circuit order).
                if outdoor
                    && !protected
                    && tile.crop.as_ref().is_some_and(|crop| crop.withered != Some(true))
                    && night.crop_damage_chance > 0
                    && rng.chance(night.crop_damage_chance)
                {
                    tile.crop = None;
                }
                // Pests (M5) eat what the storm left.
                if outdoor
                    && !protected
                    && pest_chance > 0
                    && tile.crop.as_ref().is_some_and(|crop| crop.withered != Some(true))
                    && rng.chance(pest_chance)
                {
                    tile.crop = None;
                }
                if let Some(crop) = tile.crop.as_mut() {
                    let ruling = rulings.iter().find(|ruling| ruling.crop_type == crop.r#type);
                    let held_back =
                        (!unmet.is_empty() && unmet.contains(&(x, y))) || ruling.is_some_and(|ruling| !ruling.grows);
                    grow_crop_overnight(&mut crop_types, crop, held_back, all_seasons, ruling.map(|r| r.withers));
                }
                let plantable = terrains.plantable(&tile.background);
                settle_soil_overnight(tile, plantable, outdoor && night.waters_outdoor_soil, next.day);
                respawn_node(tile, &node_types, next.day);
            }
        }
    }
}

/// The terrain rules the night pass asks of every tile, remembered by terrain id: a map uses a
/// handful of terrains on thousands of tiles.
struct TerrainRules<'c> {
    ctx: &'c EngineContext,
    /// Terrain id → (plantable, indoor).
    known: Vec<(&'c str, bool, bool)>,
}

impl<'c> TerrainRules<'c> {
    fn new(ctx: &'c EngineContext) -> Self {
        Self { ctx, known: Vec::new() }
    }

    /// (plantable, indoor) of the terrain `id` (an unknown terrain is neither).
    fn rules(&mut self, id: &str) -> (bool, bool) {
        if let Some(&(_, plantable, indoor)) = self.known.iter().find(|(known, ..)| *known == id) {
            return (plantable, indoor);
        }
        match self.ctx.terrain(id) {
            Some(terrain) => {
                if self.known.len() < 32 {
                    self.known.push((terrain.id.as_str(), terrain.plantable, terrain.indoor));
                }
                (terrain.plantable, terrain.indoor)
            }
            None => (false, false),
        }
    }

    fn plantable(&mut self, id: &str) -> bool {
        self.rules(id).0
    }

    /// Whether a terrain on any of the tile's layers keeps the weather off it.
    fn indoor(&mut self, tile: &Tile) -> bool {
        self.rules(&tile.background).1
            || tile.overlay.as_deref().is_some_and(|id| self.rules(id).1)
            || tile.object.as_deref().is_some_and(|id| self.rules(id).1)
    }
}

/// The crop definitions the night pass meets, and whether each grows in the new season. A farm
/// grows a handful of crop types on thousands of tiles, so the last few types found answer
/// nearly every tile with a string comparison instead of hashing the type again.
struct CropTypes<'c> {
    content: &'c GameContent,
    new_season: &'c str,
    /// Types found so far (at most [`CropTypes::RECENT`]): the content's own key, the
    /// definition, and whether it is in season.
    recent: Vec<(&'c str, &'c CropDefinition, bool)>,
    /// The entry of `recent` the next new type replaces once it is full.
    next: usize,
}

impl<'c> CropTypes<'c> {
    const RECENT: usize = 8;

    fn new(content: &'c GameContent, new_season: &'c str) -> Self {
        Self { content, new_season, recent: Vec::with_capacity(Self::RECENT), next: 0 }
    }

    /// The definition of `crop_type` and whether it grows in the new season (what
    /// `content.crops.get(crop_type)` and a look at its seasons answer).
    fn get(&mut self, crop_type: &str) -> Option<(&'c CropDefinition, bool)> {
        if let Some(&(_, definition, in_season)) = self.recent.iter().find(|(key, ..)| *key == crop_type) {
            return Some((definition, in_season));
        }
        let (key, definition) = self.content.crops.get_key_value(crop_type)?;
        let in_season = definition.seasons.iter().any(|season| season == self.new_season);
        let entry = (key.as_str(), definition, in_season);
        if self.recent.len() < Self::RECENT {
            self.recent.push(entry);
        } else {
            self.recent[self.next] = entry;
            self.next = (self.next + 1) % Self::RECENT;
        }
        Some((definition, in_season))
    }
}

/// One night of growth for a live crop: a watered crop grows a day, a dry one goes a day
/// without water, and a crop out of the new season withers. A crop `held_back` by its growth
/// requirements does neither: it waits for a night that suits it. A withered crop or one of an
/// unknown type is left alone.
fn grow_crop_overnight(
    crop_types: &mut CropTypes<'_>,
    crop: &mut Crop,
    held_back: bool,
    all_seasons: bool,
    withers: Option<bool>,
) {
    if crop.withered == Some(true) {
        return;
    }
    let Some((definition, in_season)) = crop_types.get(&crop.r#type) else { return };
    if held_back {
        // No growth tonight; the water is used up all the same.
    } else if crop.watered {
        crop.days_grown = Some(crop.days_grown.unwrap_or(0).saturating_add(1));
        crop.days_without_water = 0;
    } else {
        crop.days_without_water = crop.days_without_water.saturating_add(1);
    }
    crop.watered = false;
    crop.stage = crops::compute_crop_stage(crop, definition);
    // Season check happens against the NEW season, unless a `growth` decision ruled (#247).
    if withers.unwrap_or(!in_season && !all_seasons) {
        crop.withered = Some(true);
    }
}

/// Unfertilized watered soil dries out overnight — unless the new day's weather waters it
/// (`rained`: rain or a storm on an outdoor tile, M4), which also waters a live crop. Only soil
/// (`plantable` ground) takes the rain.
fn settle_soil_overnight(tile: &mut Tile, plantable: bool, rained: bool, new_day: u32) {
    if rained && plantable {
        tile.soil_moisture = 100;
        if tile.soil_state.as_deref() != Some(soil_states::FERTILIZED) {
            set_text(&mut tile.soil_state, soil_states::WATERED);
        }
        if let Some(crop) = tile.crop.as_mut() {
            if crop.withered != Some(true) {
                crop.watered = true;
                crop.last_watered_day = Some(new_day);
                crop.days_without_water = 0;
            }
        }
    } else {
        tile.soil_moisture = 0;
        if tile.soil_state.as_deref() == Some(soil_states::WATERED) {
            set_text(&mut tile.soil_state, soil_states::DRY);
        }
    }
}

/// Sets an optional text field to `text`, reusing the string it holds (every tilled tile
/// changes its soil state each night).
fn set_text(slot: &mut Option<String>, text: &str) {
    match slot {
        Some(current) => {
            if current != text {
                current.clear();
                current.push_str(text);
            }
        }
        None => *slot = Some(text.to_owned()),
    }
}

/// A depleted node whose type respawns comes back at full health once enough days passed.
fn respawn_node(tile: &mut Tile, node_types: &IndexMap<&str, &NodeTypeDefinition>, new_day: u32) {
    let respawned = tile.node.as_ref().and_then(|node| {
        let depleted_on_day = node.depleted_on_day?;
        let definition = node_types.get(node.type_id.as_str())?;
        let respawn_days = definition.respawn_after()?;
        (i64::from(new_day) - i64::from(depleted_on_day) >= i64::from(respawn_days)).then(|| TileNode {
            type_id: node.type_id.clone(),
            remaining_health: definition.health,
            ..TileNode::default()
        })
    });
    if let Some(node) = respawned {
        tile.node = Some(node);
    }
}

/// A collapse moves the player to the game's wake spot (#243), when it has one that exists;
/// otherwise they come to where they fell.
fn wake_after_collapse(ctx: &EngineContext, state: &mut GameState) -> Effects {
    let Some(spot) = crate::schema::Rules::of(&ctx.content.settings).collapse_wake else { return Vec::new() };
    if spot.scene_id.is_empty() || crate::world::world_movement::ensure_scene(ctx, state, &spot.scene_id).is_none() {
        return Vec::new();
    }
    state.player.move_intent = Default::default();
    let (landed, landing) = crate::world::world_movement::land_player(ctx, state, &spot.scene_id, spot.x, spot.y);
    let mut effects = vec![Effect::SceneChanged { scene_id: spot.scene_id.clone(), x: landed.x, y: landed.y }];
    effects.extend(landing);
    effects
}

/// The player's energy and money on the new date: full energy after a sleep; after a collapse
/// the money penalty (with its message) and part of the energy; after a rollover nobody slept
/// through, what they had plus the rollover's share (at most all of it).
fn wake_energy_and_money(
    ctx: &EngineContext,
    state: &GameState,
    recovery: Recovery,
    effects: &mut Effects,
) -> (i32, i64) {
    let settings = &ctx.content.settings;
    let max_energy = crate::buffs::max_energy(ctx, state);
    let mut money = state.player.money;
    match recovery {
        Recovery::Sleep => return (max_energy, money),
        Recovery::Fraction(fraction) => {
            let back = units::div_round(
                i64::from(max_energy) * i64::from(fraction.min(units::MILLI_ONE)),
                i64::from(units::MILLI_ONE),
            );
            let energy = (i64::from(state.player.energy) + back).clamp(0, i64::from(max_energy));
            return (i32::try_from(energy).unwrap_or(max_energy), money);
        }
        Recovery::Collapse => {}
    }
    // Neither a negative penalty nor a negative balance may pay the player for collapsing.
    let penalty = money.max(0).min(settings.collapse_money_penalty.max(0));
    money = money.saturating_sub(penalty);
    effects.push(Effect::say(message_levels::ERROR, messages::COLLAPSED.with(&[&penalty])));
    // A collapse restores round(max × fraction) whole points (the fraction in thousandths).
    let whole_points = units::div_round(
        i64::from(max_energy) * i64::from(settings.collapse_energy_fraction),
        i64::from(units::MILLI_ONE) * i64::from(units::ENERGY_POINT),
    );
    (units::points(i32::try_from(whole_points).unwrap_or(i32::MAX)), money)
}

/// The morning's messages and hooks: a new season or year, the new day, today's festival.
fn announce_new_day(
    ctx: &EngineContext,
    next: &NextDate,
    previous_season: &str,
    previous_year: u32,
    effects: &mut Effects,
) {
    let calendar = &ctx.content.settings.calendar;
    if next.season != previous_season {
        let new_season_name = effective_seasons(calendar)[next.season_index].name.clone();
        effects.push(Effect::say(message_levels::INFO, messages::SEASON_ARRIVED.with(&[&new_season_name])));
        ctx.emit(HookEvent::SeasonChange(SeasonChangeHookPayload {
            season: next.season.clone(),
            previous_season: previous_season.to_owned(),
            year: next.year,
        }));
    }
    if next.year != previous_year {
        effects.push(Effect::say(message_levels::INFO, messages::YEAR_BEGINS.with(&[&next.year])));
        ctx.emit(HookEvent::YearStart(YearStartHookPayload { year: next.year }));
    }

    effects.push(Effect::DayStarted { day: next.day, season: next.season.clone(), year: next.year });
    effects.push(Effect::say(
        message_levels::SUCCESS,
        messages::DAY_OF_SEASON.with_args(vec![
            messages::Arg::text(next.day_of_season),
            messages::season_noun(&next.season),
            messages::Arg::text(next.year),
        ]),
    ));

    if let Some(festival) = festival_on(calendar, &next.season, next.day_of_season) {
        effects.push(Effect::say(message_levels::INFO, messages::FESTIVAL_TODAY.with(&[&festival.name])));
    }

    ctx.emit(HookEvent::DayStart(DayHookPayload { day: next.day, season: next.season.clone(), year: next.year }));
}

/// TS `(response as { weatherId?: unknown } | null)?.weatherId`, then `typeof override === 'string'`.
/// The Rust [`crate::hooks::WeatherRollListener`] already answers with the `weatherId` strings
/// (one per responding listener), so every response is a string override.
fn read_weather_id_override(response: &str) -> Option<&str> {
    Some(response)
}
