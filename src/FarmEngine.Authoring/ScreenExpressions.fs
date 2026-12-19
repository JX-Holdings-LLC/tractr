namespace FarmEngine.Authoring

open System

/// The expressions of a game's own screens (`UiScreen`), read the way the game reads them
/// (`farm_runtime::screen_bind`): names (`player.money`, a row's `quantity`, `local.tab`), numbers,
/// `'texts'`, `true` and `false`, with `!`, `* / %`, `+ -`, `< <= > >=`, `== !=`, `&&`, `||` and
/// brackets. Nothing is evaluated here: the editor only needs to know that an expression reads,
/// and which names it reads.
module ScreenExpressions =
    type private Token =
        | Number
        | Text
        | Name of string
        | Op of string
        | Open
        | Close

    let private operators =
        [ "&&"; "||"; "=="; "!="; "<="; ">="; "<"; ">"; "+"; "-"; "*"; "/"; "%"; "!" ]

    let private nameChar (c: char) =
        Char.IsLetterOrDigit c || c = '_' || c = ':' || c = '.'

    let private tokens (source: string) : Result<Token list, string> =
        let chars = source.ToCharArray()
        let out = Collections.Generic.List<Token>()
        let mutable at = 0
        let mutable error = None

        let next (i: int) =
            if i < chars.Length then Some chars.[i] else None

        // A hyphen inside a name belongs to it (`county-fair:ribbon`); with a space before or
        // after, it is a minus.
        let nameEnd (start: int) (dotAfterHyphen: bool) =
            let mutable finish = start

            while finish < chars.Length
                  && (nameChar chars.[finish]
                      || (chars.[finish] = '-'
                          && (match next (finish + 1) with
                              | Some c -> nameChar c && (dotAfterHyphen || c <> '.')
                              | None -> false))) do
                finish <- finish + 1

            finish

        while error.IsNone && at < chars.Length do
            let c = chars.[at]

            if Char.IsWhiteSpace c then
                at <- at + 1
            elif c = '(' then
                out.Add Open
                at <- at + 1
            elif c = ')' then
                out.Add Close
                at <- at + 1
            elif c = '\'' || c = '"' then
                match Array.IndexOf(chars, c, at + 1) with
                | -1 -> error <- Some(sprintf "a text that starts with %c has no end" c)
                | finish ->
                    out.Add Text
                    at <- finish + 1
            elif Char.IsAsciiDigit c then
                let mutable finish = at

                while finish < chars.Length
                      && (Char.IsAsciiDigit chars.[finish] || chars.[finish] = '.') do
                    finish <- finish + 1

                // A digit can start an id too (`3-day-pass`): a name unless it reads as a number.
                let whole = nameEnd finish true
                let text = String(chars, at, whole - at)

                if whole = finish then
                    match Double.TryParse(text, Globalization.NumberStyles.Float, Globalization.CultureInfo.InvariantCulture) with
                    | true, _ -> out.Add Number
                    | _ -> error <- Some(sprintf "\"%s\" is not a number" text)
                else
                    out.Add(Name text)

                at <- whole
            elif nameChar c && c <> '.' && c <> ':' then
                let finish = nameEnd at false
                out.Add(Name(String(chars, at, finish - at)))
                at <- finish
            else
                let rest = String(chars, at, min 2 (chars.Length - at))

                match
                    operators
                    |> List.tryFind (fun (op: string) -> rest.StartsWith(op, StringComparison.Ordinal))
                with
                | Some op ->
                    out.Add(Op op)
                    at <- at + op.Length
                | None -> error <- Some(sprintf "unexpected \"%c\"" c)

        match error with
        | Some message -> Error message
        | None -> Ok(List.ofSeq out)

    /// How deep brackets and prefix operators may nest in an expression (the game's
    /// `screen_bind::MAX_NESTING`).
    [<Literal>]
    let MaxNesting = 64

    /// Checks that the tokens are one expression (the game's grammar, without its values).
    let private parse (tokens: Token list) : Result<unit, string> =
        let items = Array.ofList tokens
        let mutable at = 0
        let mutable error = None
        // Brackets and prefix operators recurse once each: a shared project must not choose how
        // deep (a stack overflow can't be caught). The game's parser has the same limit.
        let mutable depth = 0

        let takeOp (ops: string list) =
            if at < items.Length then
                match items.[at] with
                | Op op when List.contains op ops ->
                    at <- at + 1
                    true
                | _ -> false
            else
                false

        let levels =
            [
                [ "||" ]
                [ "&&" ]
                [ "=="; "!="; "<="; ">="; "<"; ">" ]
                [ "+"; "-" ]
                [ "*"; "/"; "%" ]
            ]

        let rec binary (remaining: string list list) =
            match remaining with
            | [] -> unary ()
            | ops :: rest ->
                binary rest

                while error.IsNone && takeOp ops do
                    binary rest

        and unary () =
            if error.IsNone then
                if depth >= MaxNesting then
                    error <- Some(sprintf "the expression is nested too deeply (at most %d levels)" MaxNesting)
                elif takeOp [ "!"; "-" ] then
                    depth <- depth + 1
                    unary ()
                    depth <- depth - 1
                elif at >= items.Length then
                    error <- Some "the expression ends early"
                else
                    let token = items.[at]
                    at <- at + 1

                    match token with
                    | Number
                    | Text
                    | Name _ -> ()
                    | Open ->
                        depth <- depth + 1
                        binary levels
                        depth <- depth - 1

                        if error.IsNone then
                            if at < items.Length && items.[at] = Close then
                                at <- at + 1
                            else
                                error <- Some "a bracket is not closed"
                    | Close -> error <- Some "unexpected \")\""
                    | Op op -> error <- Some(sprintf "unexpected \"%s\"" op)


        if items.Length > 0 then
            binary levels

            if error.IsNone && at < items.Length then
                error <- Some "more than one expression"

        match error with
        | Some message -> Error message
        | None -> Ok()

    /// The names `expression` reads, or why it does not read as an expression.
    let names (expression: string) : Result<string list, string> =
        // `"{quantity > 1}"` and `"quantity > 1"` are the same expression.
        let trimmed = expression.Trim()

        let inner =
            if
                trimmed.StartsWith "{"
                && trimmed.EndsWith "}"
                && trimmed.Length >= 2
                && not (trimmed.Substring(1, trimmed.Length - 2).Contains "{")
                && not (trimmed.Substring(1, trimmed.Length - 2).Contains "}")
            then
                trimmed.Substring(1, trimmed.Length - 2)
            else
                trimmed

        tokens inner
        |> Result.bind (fun found ->
            parse found
            |> Result.map (fun () ->
                found
                |> List.choose (fun token ->
                    match token with
                    | Name name when name <> "true" && name <> "false" -> Some name
                    | _ -> None)))
        |> Result.mapError (fun message -> sprintf "\"%s\": %s" expression message)

    /// The expressions in the braces of `text` (`"{count} of {max}"`; `{{` is a brace), or why
    /// the text does not read.
    let inText (text: string) : Result<string list, string> =
        let found = Collections.Generic.List<string>()
        let mutable i = 0
        let mutable error = None

        while error.IsNone && i < text.Length do
            let c = text.[i]

            if (c = '{' || c = '}') && i + 1 < text.Length && text.[i + 1] = c then
                i <- i + 2
            elif c = '{' then
                match text.IndexOf('}', i + 1) with
                | -1 -> error <- Some(sprintf "\"%s\": a { is not closed" text)
                | finish ->
                    found.Add(text.Substring(i + 1, finish - i - 1))
                    i <- finish + 1
            else
                i <- i + 1

        match error with
        | Some message -> Error message
        | None -> Ok(List.ofSeq found)

    /// The names every expression in the braces of `text` reads.
    let namesInText (text: string) : Result<string list, string> =
        inText text
        |> Result.bind (fun expressions ->
            (Ok [], expressions)
            ||> List.fold (fun acc expression ->
                match acc, names expression with
                | Error message, _ -> Error message
                | _, Error message -> Error message
                | Ok all, Ok more -> Ok(all @ more)))
