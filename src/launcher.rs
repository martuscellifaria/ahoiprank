use std::process::Command;

fn split_args(s: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars().peekable();
    let mut quote: Option<char> = None;

    while let Some(ch) = chars.next() {
        match quote {
            Some('\'') if ch == '\'' => {
                if chars.peek() == Some(&'\\') {
                    let mut look = chars.clone();
                    look.next();
                    if look.next() == Some('\'') && look.next() == Some('\'') {
                        chars.next();
                        chars.next();
                        chars.next();
                        cur.push('\'');
                        continue;
                    }
                }
                quote = None;
            }
            Some(q) if ch == q => quote = None,
            Some(_) => cur.push(ch),
            None if ch == '\'' || ch == '"' => quote = Some(ch),
            None if ch.is_whitespace() => {
                if !cur.is_empty() {
                    args.push(std::mem::take(&mut cur));
                }
            }
            None => cur.push(ch),
        }
    }
    if !cur.is_empty() {
        args.push(cur);
    }
    args
}

pub fn launch(exec: &str) {
    let args = split_args(exec);
    let Some((prog, rest)) = args.split_first() else {
        return;
    };
    let _ = Command::new(prog).args(rest).spawn();
}
