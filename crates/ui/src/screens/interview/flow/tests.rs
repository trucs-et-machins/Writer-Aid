use wa_domain::{FieldType, TemplateSpec, Timestamp, builtin, starter_templates};

use super::super::prompts::Lang;
use super::{Step, Walk, can_interview, questions};

fn template(kind: &str) -> TemplateSpec {
    starter_templates(Timestamp::from_millis(0))
        .expect("starter templates")
        .into_iter()
        .filter_map(|page| page.meta.template)
        .find(|spec| spec.kind.as_str() == kind)
        .expect("built-in kind")
}

#[test]
fn a_character_sheet_becomes_one_question_per_field() {
    let asked = questions(&template(builtin::CHARACTER), "Maren", Lang::English);
    let keys: Vec<&str> = asked.iter().map(|question| question.key.as_str()).collect();
    assert_eq!(keys, ["role", "age", "home", "groups", "want", "fear"]);
    assert_eq!(asked[1].prompt, "How old is Maren?");
    assert_eq!(asked[1].ty, FieldType::Number);
    assert_eq!(asked[4].help, "What they are chasing", "hint kept");
}

#[test]
fn every_built_in_field_has_its_own_question() {
    for kind in [builtin::CHARACTER, builtin::PLACE, builtin::LORE] {
        for lang in [Lang::English, Lang::French] {
            for question in questions(&template(kind), "Iris", lang) {
                assert!(
                    !question.prompt.starts_with("What is") && !question.prompt.contains(" d’Iris"),
                    "{kind}: {} fell back",
                    question.key.as_str()
                );
            }
        }
    }
}

#[test]
fn only_story_bible_kinds_with_fields_are_interviewed() {
    assert!(can_interview(&template(builtin::PLACE)));
    let mut empty = template(builtin::PLACE);
    empty.fields.clear();
    assert!(!can_interview(&empty));
    assert_eq!(questions(&empty, "Port", Lang::English), vec![]);
    assert!(!can_interview(&template(builtin::SCENE)), "manuscript kind");
}

#[test]
fn next_walks_to_the_end() {
    let mut walk = Walk::new(3);
    assert_eq!(
        (walk.step(), walk.counter()),
        (Step::Asking(0), "1 of 3".to_owned())
    );
    walk.next();
    walk.next();
    assert_eq!(walk.step(), Step::Asking(2));
    walk.next();
    assert_eq!(walk.step(), Step::Done);
    walk.next();
    assert_eq!(walk.step(), Step::Done, "stays done");
    assert!((walk.fraction() - 1.0).abs() < f64::EPSILON);
}

#[test]
fn back_stays_on_the_first_and_leaves_the_end() {
    let mut walk = Walk::new(2);
    walk.back();
    assert_eq!(walk.step(), Step::Asking(0), "first");
    walk.next();
    walk.next();
    walk.back();
    assert_eq!(walk.step(), Step::Asking(1), "from the end");
}

#[test]
fn skipped_questions_are_remembered_until_answered() {
    let mut walk = Walk::new(3);
    walk.skip();
    walk.next();
    walk.skip();
    assert_eq!((walk.step(), walk.skipped()), (Step::Done, vec![0, 2]));
    walk.go(0);
    walk.next();
    assert_eq!(walk.skipped(), vec![2], "answered later");
    walk.go(7);
    assert_eq!(walk.step(), Step::Asking(1), "no such question");
    walk.restart();
    assert_eq!((walk.step(), walk.skipped()), (Step::Asking(0), vec![]));
}

#[test]
fn no_questions_is_done_at_once() {
    let mut walk = Walk::new(0);
    assert_eq!(walk.step(), Step::Done);
    walk.back();
    assert_eq!(walk.step(), Step::Done);
    assert!(walk.is_empty());
}

#[test]
fn a_link_can_start_anywhere() {
    assert_eq!(Walk::starting(4, Some("3")).step(), Step::Asking(2));
    assert_eq!(Walk::starting(4, Some("done")).step(), Step::Done);
    assert_eq!(
        Walk::starting(4, Some("9")).step(),
        Step::Asking(0),
        "too far"
    );
    assert_eq!(
        Walk::starting(4, Some("0")).step(),
        Step::Asking(0),
        "from one"
    );
    assert_eq!(Walk::starting(4, None).step(), Step::Asking(0));
    let half = Walk::starting(4, Some("2")).fraction();
    assert!((half - 0.5).abs() < f64::EPSILON, "2 of 4");
}
