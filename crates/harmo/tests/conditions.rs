use harmo::conditions::{Basis, rule_name};

/// The highest decision number of docs/design/listener-state.md: the last item of its list of decisions.
fn decisions_in_design() -> u8 {
    let design = include_str!("../../../docs/design/listener-state.md");
    let list = design.split("## Decisions the sources do not settle").nth(1).unwrap();
    let numbers = list.lines().filter_map(|line| line.split_once(". **")?.0.trim().parse::<u8>().ok());
    numbers.max().unwrap()
}

/// The numbers that the source of the conditions gives as `Decision(4)`.
fn decisions_cited() -> Vec<u8> {
    let source = include_str!("../src/conditions.rs");
    let after = source.split("Decision(").skip(1);
    after.filter_map(|rest| rest.split(')').next()?.parse().ok()).collect()
}

#[test]
fn every_condition_cites_a_decision_that_the_design_numbers() {
    let highest = decisions_in_design();
    assert!(decisions_cited().iter().all(|n| (1..=highest).contains(n)));
}

#[test]
fn every_decision_cited_has_a_name_of_its_own() {
    let unnamed: Vec<u8> = decisions_cited()
        .into_iter()
        .filter(|&n| rule_name(Basis::Decision(n)) == "a rule of the design")
        .collect();
    assert!(unnamed.is_empty(), "{unnamed:?}");
}
