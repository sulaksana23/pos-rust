/// Decodes an uploaded CSV. Excel on Windows saves plain "CSV" as Windows-1252, not UTF-8.
pub fn decode(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.trim_start_matches('\u{feff}').to_owned(),
        Err(_) => bytes.iter().map(|byte| char::from(*byte)).collect(),
    }
}

/// Excel with Indonesian settings separates columns with semicolons instead of commas.
pub fn separator(header: &str) -> char {
    if header.matches(';').count() > header.matches(',').count() {
        ';'
    } else {
        ','
    }
}

/// Splits one CSV line into trimmed fields, honouring double quotes like PHP's fgetcsv.
pub fn fields(line: &str, separator: char) -> Vec<String> {
    let mut fields: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();

    while let Some(character) = chars.next() {
        if quoted {
            if character == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    current.push('"');
                } else {
                    quoted = false;
                }
            } else {
                current.push(character);
            }
        } else if character == '"' {
            quoted = true;
        } else if character == separator {
            fields.push(current.trim().to_owned());
            current = String::new();
        } else {
            current.push(character);
        }
    }

    fields.push(current.trim().to_owned());
    fields
}

/// Column names in lower case, with spaces read as underscores.
pub fn header(line: &str, separator: char) -> Vec<String> {
    fields(line, separator)
        .into_iter()
        .map(|column| column.to_lowercase().replace(' ', "_"))
        .collect()
}

/// A whole number as people type it in a spreadsheet: `15000`, `15.000`, `15,000` or `Rp 15.000`.
pub fn whole_number(value: &str) -> Option<i64> {
    let value = value.trim();
    let value = value.strip_prefix("Rp").unwrap_or(value).trim_start_matches('.').trim();
    let groups: Vec<&str> = value.split(['.', ',']).collect();
    let digits = groups.concat();
    let grouped = groups.len() == 1
        || ((1..=3).contains(&groups[0].len())
            && groups[1..].iter().all(|group| group.len() == 3)
            && !(value.contains('.') && value.contains(',')));

    (grouped && !digits.is_empty() && digits.chars().all(|character| character.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}
