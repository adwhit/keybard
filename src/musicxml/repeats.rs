//! Expand simple repeat sections and numbered endings before scheduling.
use super::{Node, Result, invalid};

pub(super) fn order(measures: &[Node<'_, '_>]) -> Result<Vec<usize>> {
    let mut start = None;
    let mut next = 0;
    let mut ending = 0u16;
    let mut passes = Vec::new();
    let mut result = Vec::new();
    for (i, m) in measures.iter().enumerate() {
        let mut close = false;
        let mut times = None;
        for mark in m
            .children()
            .filter(|n| n.has_tag_name("barline"))
            .flat_map(|n| n.children())
        {
            match (mark.tag_name().name(), mark.attribute("type")) {
                ("ending", Some("start")) => {
                    ending = 0;
                    for label in mark.attribute("number").unwrap_or("").split(',') {
                        let pass = label.trim().parse::<u8>().map_err(invalid)?;
                        if !(1..=16).contains(&pass) {
                            return Err(invalid("invalid ending number"));
                        }
                        ending |= 1 << (pass - 1);
                    }
                }
                ("ending", Some("stop" | "discontinue")) => close = true,
                ("repeat", _) => match mark.attribute("direction") {
                    Some("forward") => {
                        if start.replace(i).is_some() {
                            return Err(invalid("nested repeats are unsupported"));
                        }
                    }
                    Some("backward") => {
                        times = Some(
                            mark.attribute("times")
                                .unwrap_or("2")
                                .parse::<u8>()
                                .map_err(invalid)?,
                        )
                    }
                    _ => return Err(invalid("unknown repeat direction")),
                },
                _ => {}
            }
        }
        passes.push(ending);
        if close {
            ending = 0;
        }
        result.push(i);
        if let Some(count) = times {
            if !(1..=16).contains(&count) {
                return Err(invalid("repeat count outside 1–16"));
            }
            let first = start.take().unwrap_or(next);
            result.truncate(result.len() - (i + 1 - first));
            for pass in 1..=count {
                result.extend(
                    (first..=i).filter(|&j| passes[j] == 0 || passes[j] & (1 << (pass - 1)) != 0),
                );
            }
            next = i + 1;
        }
    }
    Ok(result)
}
