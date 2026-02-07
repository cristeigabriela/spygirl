use std::io::{
    self,
    Write,
};

use colored::Colorize;

/// Width of the text inside the debug brackets (e.g. `[python.exe      ]`).
pub const TAG_WIDTH: usize = 20;

/// Palette of bright, distinct colors for per-process-name tags.
const COLOR_PALETTE: &[(u8, u8, u8)] = &[
    (255, 107, 107), // red
    (78, 205, 196),  // teal
    (255, 230, 109), // yellow
    (162, 155, 254), // lavender
    (0, 210, 211),   // cyan
    (255, 154, 162), // salmon
    (181, 234, 215), // mint
    (255, 183, 77),  // orange
    (179, 136, 255), // purple
    (130, 204, 221), // sky
];

/// Simple hash to pick a stable color index from a process name.
fn name_color(name: &str) -> (u8, u8, u8) {
    let hash = name.bytes().fold(5381u32, |h, b| {
        h.wrapping_mul(33).wrapping_add(u32::from(b))
    });
    COLOR_PALETTE[(hash as usize) % COLOR_PALETTE.len()]
}

/// Format a colored debug tag like `[python.exe      ]` padded to a fixed width,
/// colored uniquely per process name.
pub fn debug_tag(label: &str) -> String {
    let (r, g, b) = name_color(label);
    let padded = format!("[{label:<TAG_WIDTH$}]");
    padded.truecolor(r, g, b).bold().to_string()
}

/// Split a command line string into tokens, respecting double-quoted strings.
fn tokenize_cmdline(cmdline: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;

    for ch in cmdline.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                current.push(ch);
            }
            ' ' if !in_quotes => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

/// Format a command line with the executable highlighted and flags colored.
pub fn format_command_line(cmdline: &str) -> String {
    let tokens = tokenize_cmdline(cmdline);
    if tokens.is_empty() {
        return cmdline.dimmed().to_string();
    }

    let mut parts = vec![tokens[0].bright_cyan().bold().to_string()];
    for token in &tokens[1..] {
        if token.starts_with('-') {
            parts.push(token.yellow().to_string());
        } else {
            parts.push(token.normal().to_string());
        }
    }
    parts.join(" ")
}

/// Prompt the user with a yes/no question. Returns `true` if they answer "y".
pub fn prompt_yn(message: &str) -> bool {
    print!("{} ", message.white().underline());
    io::stdout().flush().ok();

    let mut response = String::new();
    if io::stdin().read_line(&mut response).is_ok() {
        response.trim().eq_ignore_ascii_case("y")
    } else {
        false
    }
}
