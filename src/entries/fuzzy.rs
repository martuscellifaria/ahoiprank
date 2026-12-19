fn fuzzy_score(term: &str, target: &str) -> f64 {
    if term.is_empty() {
        return 0.0;
    }
    if target.is_empty() {
        return -1e9;
    }

    let term: Vec<char> = term.chars().collect();
    let target: Vec<char> = target.chars().collect();

    let mut score = 0.0;
    let mut term_index = 0;
    let mut last_match: i32 = -2;
    let mut consecutive = 0;

    for (target_index, &tc) in target.iter().enumerate() {
        if term_index >= term.len() {
            break;
        }
        if tc != term[term_index] {
            continue;
        }

        let mut char_score = 0.0;
        if target_index == 0 {
            char_score += 2.0;
        } else {
            let prev = target[target_index - 1];
            if matches!(prev, ' ' | '-' | '_' | '.' | '/') {
                char_score += 1.0;
            }
        }

        if last_match == target_index as i32 - 1 {
            consecutive += 1;
            char_score += 1.0 + consecutive as f64 * 0.5;
        } else {
            consecutive = 0;
            if last_match >= 0 {
                let gap = target_index as i32 - last_match - 1;
                char_score -= gap as f64 * 0.5;
            }
        }

        score += char_score;
        last_match = target_index as i32;
        term_index += 1;
    }

    if term_index < term.len() {
        return -1e9;
    }

    score -= target.len() as f64 * 0.01;
    score
}

pub fn fuzzy_score_multi(query: &str, target: &str) -> f64 {
    let terms: Vec<&str> = query.split_whitespace().collect();
    if terms.is_empty() {
        return 0.0;
    }

    let mut total = 0.0;
    for term in terms {
        let s = fuzzy_score(term, target);
        if s < -1e8 {
            return -1e9;
        }
        total += s;
    }
    total
}
