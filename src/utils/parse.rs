use anyhow::{bail, Result};

pub fn parse_line_spec(spec: &str) -> Result<Vec<i64>> {
    let mut results = Vec::new();
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        bail!("line spec is empty");
    }

    for part in trimmed.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((start, end)) = part.split_once('-') {
            let start: i64 = start.trim().parse()?;
            let end: i64 = end.trim().parse()?;
            if start <= 0 || end <= 0 {
                bail!("line numbers must be positive");
            }
            if start > end {
                bail!("line range start greater than end");
            }
            for line in start..=end {
                results.push(line);
            }
        } else {
            let line: i64 = part.parse()?;
            if line <= 0 {
                bail!("line numbers must be positive");
            }
            results.push(line);
        }
    }

    if results.is_empty() {
        bail!("line spec produced no lines");
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_single_line() {
        let lines = parse_line_spec("5").unwrap();
        assert_eq!(lines, vec![5]);
    }

    #[test]
    fn parse_range() {
        let lines = parse_line_spec("2-4").unwrap();
        assert_eq!(lines, vec![2, 3, 4]);
    }

    #[test]
    fn parse_mixed() {
        let lines = parse_line_spec("1,3-4").unwrap();
        assert_eq!(lines, vec![1, 3, 4]);
    }
}
