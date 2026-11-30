use monsters::{Horde, HordeBehaviourId, MonsterGroupId, SubmapPosition};

use crate::case::{Case, CaseError};
use crate::content::harness_dir;

struct HordeDirective {
    east: i32,
    south: i32,
    group: String,
    population: u32,
    behaviour: Option<String>,
    interest: Option<i32>,
    target: Option<(i32, i32)>,
    standing: bool,
    dying: bool,
}

fn number<T: std::str::FromStr>(token: Option<&str>, line: &str) -> Result<T, CaseError> {
    token
        .and_then(|token| token.parse().ok())
        .ok_or_else(|| CaseError(format!("a horde directive without its numbers: {line}")))
}

fn directive(line: &str) -> Result<HordeDirective, CaseError> {
    let mut tokens = line.split_whitespace().skip(1);
    let east = number(tokens.next(), line)?;
    let south = number(tokens.next(), line)?;
    let group = tokens
        .next()
        .ok_or_else(|| CaseError(format!("a horde directive without its group: {line}")))?
        .to_owned();
    let population = number(tokens.next(), line)?;
    let mut horde = HordeDirective {
        east,
        south,
        group,
        population,
        behaviour: None,
        interest: None,
        target: None,
        standing: line.split_whitespace().next() == Some("group"),
        dying: false,
    };
    for option in tokens {
        if option == "dying" {
            horde.dying = true;
            continue;
        }
        let (name, value) = option
            .split_once('=')
            .ok_or_else(|| CaseError(format!("expected name=value, got {option}: {line}")))?;
        match name {
            "behaviour" => horde.behaviour = Some(value.to_owned()),
            "interest" => horde.interest = Some(number(Some(value), line)?),
            "target" => {
                let (east, south) = value
                    .split_once(',')
                    .ok_or_else(|| CaseError(format!("a target without a comma: {line}")))?;
                horde.target = Some((number(Some(east), line)?, number(Some(south), line)?));
            }
            "member" => {
                return Err(CaseError(format!(
                    "a Horde's stored members can't be replayed yet: {line}"
                )));
            }
            _ => return Err(CaseError(format!("unknown horde option {name}: {line}"))),
        }
    }
    Ok(horde)
}

/// The Hordes `case`'s layout (`cases/layouts/<layout>`) puts on the
/// overmap before the first turn, and the groups that are not Hordes
/// (`group` directives, `Horde::standing`), in its order, which is BN's
/// insertion order, dying out where it says `dying` (`Horde::dying`).
/// They stand as the recorder makes them: at the layout's submap from the
/// player's, with the layout's behaviour (none when it gives none), heading
/// for the layout's target from the player's submap (their own submap when
/// it gives none), with the layout's interest (0 when it
/// gives none, as a new `mongroup` has). The case itself records no
/// Horde's interest or target.
///
/// # Errors
///
/// When the layout can't be read, a `horde` directive is malformed, or it
/// gives a Horde stored members.
pub fn layout_hordes(case: &Case) -> Result<Vec<Horde>, CaseError> {
    let path = harness_dir().join("cases/layouts").join(&case.layout);
    let text = std::fs::read_to_string(&path)
        .map_err(|error| CaseError(format!("{}: {error}", path.display())))?;
    let player = case
        .recorded_turns
        .first()
        .ok_or_else(|| CaseError("the case records no turn".to_owned()))?
        .player
        .submap();
    let from_player = |east: i32, south: i32| SubmapPosition {
        x: player.x + east,
        y: player.y + south,
        z: player.z,
    };
    let mut hordes = Vec::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if !matches!(line.split_whitespace().next(), Some("horde" | "group")) {
            continue;
        }
        let read = directive(line)?;
        let position = from_player(read.east, read.south);
        let target = read
            .target
            .map_or(position, |(east, south)| from_player(east, south));
        let mut horde = Horde::new(MonsterGroupId(read.group), position, read.population)
            .heading_for(target, read.interest.unwrap_or(0));
        if let Some(behaviour) = read.behaviour {
            horde = horde.with_behaviour(HordeBehaviourId(behaviour));
        }
        if read.standing {
            horde = horde.standing();
        }
        if read.dying {
            horde = horde.dying();
        }
        hordes.push(horde);
    }
    Ok(hordes)
}
