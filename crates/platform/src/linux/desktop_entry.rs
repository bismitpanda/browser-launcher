use std::collections::HashMap;

const DESKTOP_ENTRY_GROUP: &str = "[Desktop Entry]";
const HTTP_SCHEME_HANDLER: &str = "x-scheme-handler/http";
const EXEC_SPACE: [char; 3] = [' ', '\t', '\n'];
const FLATPAK_FILE_MARKERS: [&str; 3] = ["@@", "@@u", "@@f"];

#[derive(Debug, PartialEq, Eq)]
pub struct HttpHandler {
    pub name: String,
    pub program: String,
    pub leading_arguments: Vec<String>,
    pub icon: Option<String>,
}

pub fn http_handler(text: &str) -> Option<HttpHandler> {
    let keys = desktop_entry_keys(text);
    let is_true = |key| keys.get(key).copied() == Some("true");
    if is_true("Hidden") || is_true("NoDisplay") {
        return None;
    }
    if !keys
        .get("MimeType")?
        .split(';')
        .any(|mime_type| mime_type == HTTP_SCHEME_HANDLER)
    {
        return None;
    }
    let name = unescape(keys.get("Name")?);
    if name.is_empty() {
        return None;
    }
    let mut arguments = exec_arguments(&unescape(keys.get("Exec")?))?.into_iter();
    let program = arguments.next()?;
    Some(HttpHandler {
        name,
        program,
        leading_arguments: arguments.collect(),
        icon: keys.get("Icon").map(|icon| unescape(icon)),
    })
}

fn desktop_entry_keys(text: &str) -> HashMap<&str, &str> {
    let mut keys = HashMap::new();
    let mut in_desktop_entry = false;
    for line in text.lines() {
        if line.starts_with('[') {
            in_desktop_entry = line.trim_end() == DESKTOP_ENTRY_GROUP;
        } else if in_desktop_entry && let Some((key, value)) = line.split_once('=') {
            keys.entry(key.trim()).or_insert_with(|| value.trim_start());
        }
    }
    keys
}

fn unescape(value: &str) -> String {
    let mut unescaped = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(character) = chars.next() {
        if character != '\\' {
            unescaped.push(character);
            continue;
        }
        match chars.next() {
            Some('s') => unescaped.push(' '),
            Some('n') => unescaped.push('\n'),
            Some('t') => unescaped.push('\t'),
            Some('r') => unescaped.push('\r'),
            Some('\\') | None => unescaped.push('\\'),
            Some(other) => unescaped.extend(['\\', other]),
        }
    }
    unescaped
}

pub fn exec_arguments(exec: &str) -> Option<Vec<String>> {
    Some(
        exec_words(exec)?
            .iter()
            .map(String::as_str)
            .filter_map(expand_field_codes)
            .filter(|argument| !FLATPAK_FILE_MARKERS.contains(&argument.as_str()))
            .collect(),
    )
}

fn exec_words(exec: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut chars = exec.chars().peekable();
    while chars.peek().is_some() {
        let mut word = String::new();
        let mut started = false;
        while let Some(character) = chars.next_if(|next| !EXEC_SPACE.contains(next)) {
            started = true;
            if character == '"' {
                read_quoted(&mut chars, &mut word)?;
            } else {
                word.push(character);
            }
        }
        chars.next();
        if started {
            words.push(word);
        }
    }
    Some(words)
}

fn expand_field_codes(word: &str) -> Option<String> {
    let mut expanded = String::with_capacity(word.len());
    let mut kept = word.is_empty();
    let mut chars = word.chars();
    while let Some(character) = chars.next() {
        if character != '%' {
            kept = true;
            expanded.push(character);
        } else if chars.next() == Some('%') {
            kept = true;
            expanded.push('%');
        }
    }
    kept.then_some(expanded)
}

fn read_quoted(chars: &mut impl Iterator<Item = char>, into: &mut String) -> Option<()> {
    loop {
        match chars.next()? {
            '"' => return Some(()),
            '\\' => match chars.next()? {
                escaped @ ('"' | '`' | '$' | '\\') => into.push(escaped),
                other => into.extend(['\\', other]),
            },
            other => into.push(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{HttpHandler, exec_arguments, http_handler};

    fn entry(lines: &[&str]) -> String {
        lines.join("\n")
    }

    #[test]
    fn an_entry_handling_the_http_scheme_names_its_handler_and_program() {
        let text = entry(&[
            "[Desktop Entry]",
            "Type=Application",
            "Name=Wrenfield",
            "Exec=/opt/wrenfield/wrenfield --new-window %U",
            "MimeType=text/html;x-scheme-handler/http;x-scheme-handler/https;",
        ]);

        assert_eq!(
            http_handler(&text),
            Some(HttpHandler {
                name: "Wrenfield".to_owned(),
                program: "/opt/wrenfield/wrenfield".to_owned(),
                leading_arguments: vec!["--new-window".to_owned()],
                icon: None,
            })
        );
    }

    #[test]
    fn an_entry_handling_only_the_https_scheme_is_no_http_handler() {
        let text = entry(&[
            "[Desktop Entry]",
            "Name=Wrenfield",
            "Exec=wrenfield %u",
            "MimeType=text/html;x-scheme-handler/https;",
        ]);

        assert_eq!(http_handler(&text), None);
    }

    #[test]
    fn an_entry_without_a_mime_type_list_is_no_http_handler() {
        let text = entry(&["[Desktop Entry]", "Name=Wrenfield", "Exec=wrenfield %u"]);

        assert_eq!(http_handler(&text), None);
    }

    #[test]
    fn a_hidden_entry_is_no_http_handler() {
        let text = entry(&[
            "[Desktop Entry]",
            "Name=Wrenfield",
            "Exec=wrenfield %u",
            "MimeType=x-scheme-handler/http;",
            "Hidden=true",
        ]);

        assert_eq!(http_handler(&text), None);
    }

    #[test]
    fn an_entry_not_to_be_displayed_is_no_http_handler() {
        let text = entry(&[
            "[Desktop Entry]",
            "Name=Wrenfield",
            "Exec=wrenfield %u",
            "MimeType=x-scheme-handler/http;",
            "NoDisplay=true",
        ]);

        assert_eq!(http_handler(&text), None);
    }

    #[test]
    fn an_entry_marked_hidden_false_and_no_display_false_is_an_http_handler() {
        let text = entry(&[
            "[Desktop Entry]",
            "Name=Wrenfield",
            "Exec=wrenfield %u",
            "MimeType=x-scheme-handler/http;",
            "Hidden=false",
            "NoDisplay=false",
        ]);

        assert_eq!(
            http_handler(&text).map(|handler| handler.program),
            Some("wrenfield".to_owned())
        );
    }

    #[test]
    fn an_entry_without_a_name_is_no_http_handler() {
        let text = entry(&[
            "[Desktop Entry]",
            "Exec=wrenfield %u",
            "MimeType=x-scheme-handler/http;",
        ]);

        assert_eq!(http_handler(&text), None);
    }

    #[test]
    fn an_entry_with_an_empty_name_is_no_http_handler() {
        let text = entry(&[
            "[Desktop Entry]",
            "Name=",
            "Exec=wrenfield %u",
            "MimeType=x-scheme-handler/http;",
        ]);

        assert_eq!(http_handler(&text), None);
    }

    #[test]
    fn an_entry_without_an_exec_line_is_no_http_handler() {
        let text = entry(&[
            "[Desktop Entry]",
            "Name=Wrenfield",
            "MimeType=x-scheme-handler/http;",
        ]);

        assert_eq!(http_handler(&text), None);
    }

    #[test]
    fn keys_outside_the_desktop_entry_group_are_ignored() {
        let text = entry(&[
            "[Desktop Action private]",
            "Name=Wrenfield Private",
            "Exec=wrenfield-private",
            "[Desktop Entry]",
            "Name=Wrenfield",
            "Exec=wrenfield %u",
            "MimeType=x-scheme-handler/http;",
            "[Desktop Action window]",
            "Hidden=true",
        ]);

        assert_eq!(
            http_handler(&text),
            Some(HttpHandler {
                name: "Wrenfield".to_owned(),
                program: "wrenfield".to_owned(),
                leading_arguments: vec![],
                icon: None,
            })
        );
    }

    #[test]
    fn white_space_around_the_equals_sign_is_ignored() {
        let text = entry(&[
            "[Desktop Entry]",
            "Name = Wrenfield",
            "Exec =  wrenfield %u",
            "MimeType = x-scheme-handler/http;",
        ]);

        assert_eq!(
            http_handler(&text),
            Some(HttpHandler {
                name: "Wrenfield".to_owned(),
                program: "wrenfield".to_owned(),
                leading_arguments: vec![],
                icon: None,
            })
        );
    }

    #[test]
    fn an_escaped_space_in_the_name_is_undone() {
        let text = entry(&[
            "[Desktop Entry]",
            r"Name=Wrenfield\sNightly",
            "Exec=wrenfield %u",
            "MimeType=x-scheme-handler/http;",
        ]);

        assert_eq!(
            http_handler(&text).map(|handler| handler.name),
            Some("Wrenfield Nightly".to_owned())
        );
    }

    #[test]
    fn a_backslash_in_a_quoted_exec_program_is_undone_by_both_escapings() {
        let text = entry(&[
            "[Desktop Entry]",
            "Name=Wrenfield",
            r#"Exec="/opt/wren\\\\field/wrenfield" %u"#,
            "MimeType=x-scheme-handler/http;",
        ]);

        assert_eq!(
            http_handler(&text).map(|handler| handler.program),
            Some(r"/opt/wren\field/wrenfield".to_owned())
        );
    }

    fn words(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn a_plain_exec_yields_each_word_without_its_field_codes() {
        assert_eq!(
            exec_arguments("/opt/wrenfield/wrenfield --class=Wren %U"),
            Some(words(&["/opt/wrenfield/wrenfield", "--class=Wren"]))
        );
    }

    #[test]
    fn white_space_around_and_between_words_is_skipped() {
        assert_eq!(
            exec_arguments(" \twrenfield   --new-window\t%u "),
            Some(words(&["wrenfield", "--new-window"]))
        );
    }

    #[test]
    fn a_quoted_word_keeps_its_spaces() {
        assert_eq!(
            exec_arguments(r#""/opt/Wren Field/wrenfield" "--title=Wren Field" %U"#),
            Some(words(&["/opt/Wren Field/wrenfield", "--title=Wren Field"]))
        );
    }

    #[test]
    fn escaped_reserved_characters_inside_quotes_are_undone() {
        assert_eq!(
            exec_arguments(r#""/opt/wren\$field\"s\`x\\y" %u"#),
            Some(words(&[r#"/opt/wren$field"s`x\y"#]))
        );
    }

    #[test]
    fn a_backslash_before_an_unreserved_character_inside_quotes_is_kept() {
        assert_eq!(
            exec_arguments(r#""/opt/wren\field" %u"#),
            Some(words(&[r"/opt/wren\field"]))
        );
    }

    #[test]
    fn a_double_percent_is_a_literal_percent() {
        assert_eq!(
            exec_arguments("wren%%field --zoom=90%% %u"),
            Some(words(&["wren%field", "--zoom=90%"]))
        );
    }

    #[test]
    fn a_double_percent_inside_quotes_is_a_literal_percent() {
        assert_eq!(
            exec_arguments(r#"wrenfield "--zoom=90%%""#),
            Some(words(&["wrenfield", "--zoom=90%"]))
        );
    }

    #[test]
    fn a_field_code_inside_quotes_is_dropped() {
        assert_eq!(
            exec_arguments(r#"wrenfield "--open=%u""#),
            Some(words(&["wrenfield", "--open="]))
        );
    }

    #[test]
    fn a_lone_percent_before_white_space_ends_its_word() {
        assert_eq!(
            exec_arguments("wren% --new-window"),
            Some(words(&["wren", "--new-window"]))
        );
    }

    #[test]
    fn an_empty_quoted_word_is_kept() {
        assert_eq!(
            exec_arguments(r#"wrenfield "" --new-window"#),
            Some(words(&["wrenfield", "", "--new-window"]))
        );
    }

    #[test]
    fn a_field_code_inside_a_word_is_dropped() {
        assert_eq!(
            exec_arguments("wren%cfield --icon=%i"),
            Some(words(&["wrenfield", "--icon="]))
        );
    }

    #[test]
    fn a_field_code_standing_alone_before_the_program_is_dropped() {
        assert_eq!(
            exec_arguments("%k wrenfield %u"),
            Some(words(&["wrenfield"]))
        );
    }

    #[test]
    fn flatpak_file_forwarding_markers_are_dropped() {
        assert_eq!(
            exec_arguments(
                "/usr/bin/flatpak run --branch=stable --command=wrenfield --file-forwarding \
                 org.wrenfield.Wrenfield @@u %U @@ @@f %F @@"
            ),
            Some(words(&[
                "/usr/bin/flatpak",
                "run",
                "--branch=stable",
                "--command=wrenfield",
                "--file-forwarding",
                "org.wrenfield.Wrenfield",
            ]))
        );
    }

    #[test]
    fn an_unterminated_quote_yields_no_exec_arguments() {
        assert_eq!(exec_arguments(r#"wrenfield "--title=Wren %u"#), None);
    }

    #[test]
    fn an_exec_of_only_field_codes_yields_no_word() {
        assert_eq!(exec_arguments("%U %f"), Some(words(&[])));
    }

    #[test]
    fn an_exec_of_only_field_codes_is_no_http_handler() {
        let text = entry(&[
            "[Desktop Entry]",
            "Name=Wrenfield",
            "Exec=%U %f",
            "MimeType=x-scheme-handler/http;",
        ]);

        assert_eq!(http_handler(&text), None);
    }

    #[test]
    fn an_entry_names_the_unescaped_value_of_its_icon_key_as_its_icon() {
        let text = entry(&[
            "[Desktop Entry]",
            "Name=Wrenfield",
            "Exec=wrenfield %u",
            "Icon=/opt/wren\\sfield/wrenfield.png",
            "MimeType=x-scheme-handler/http;",
        ]);

        assert_eq!(
            http_handler(&text).and_then(|handler| handler.icon),
            Some("/opt/wren field/wrenfield.png".to_owned())
        );
    }

    #[test]
    fn an_entry_without_an_icon_key_names_no_icon() {
        let text = entry(&[
            "[Desktop Entry]",
            "Name=Wrenfield",
            "Exec=wrenfield %u",
            "MimeType=x-scheme-handler/http;",
            "[Desktop Action new-window]",
            "Icon=wrenfield-window",
        ]);

        assert_eq!(http_handler(&text).map(|handler| handler.icon), Some(None));
    }
}
