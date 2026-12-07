// The weather vane. Once the player has raised it (the game's flag vane-raised), a storm the
// night rolls breaks into plain rain before it reaches the beds: the soil is still watered,
// and the hail never falls.
api.decide('weather', function (proposal, state) {
  if (proposal.weatherId === 'storm' && state.flag('vane-raised')) {
    return { weatherId: 'rain' };
  }
});
