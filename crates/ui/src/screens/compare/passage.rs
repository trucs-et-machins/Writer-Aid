//! One passage as prose: what went is struck through, what came is underlined.

use leptos::either::Either;
use leptos::prelude::{
    AnyView, ClassAttribute, CollectView, ElementChild, GlobalAttributes, IntoAny, IntoView, view,
};
use wa_domain::{Change, Passage, PassageKind, Run, Side, Style};

use super::words::label;

/// The element a jump goes to.
pub fn anchor(index: usize) -> String {
    format!("wa-change-{index}")
}

/// Passage `index`, with `after` (its button) below it.
pub fn passage<A: IntoView>(
    index: usize,
    passage: &Passage,
    back: bool,
    after: A,
) -> impl IntoView + use<A> {
    let said = if back {
        Some("Brought back".to_owned())
    } else {
        label(index, passage)
    };
    let class = format!("wa-compare__passage {}", state(passage.change, back));
    let text = if passage.kind == PassageKind::Break {
        let line = |side| {
            words(
                "* * *",
                &Run {
                    text: String::new(),
                    side,
                    styles: Vec::new(),
                },
            )
        };
        Either::Left(match passage.change {
            Change::Removed => line(Side::Old),
            Change::Added => line(Side::New),
            Change::Same | Change::Reworded | Change::MovedHere(_) | Change::MovedAway(_) => {
                line(Side::Both)
            },
        })
    } else {
        let next = passage.runs.iter().skip(1).map(Some).chain([None]);
        let runs = passage.runs.iter().zip(next);
        Either::Right(
            runs.map(|(it, beside)| view! { {run(it)}{touches(it, beside).then_some(" ")} })
                .collect_view(),
        )
    };
    view! {
        <div id=anchor(index) class=class tabindex="-1">
            {said.map(|line| view! { <p class="wa-compare__label">{line}</p> })}
            <p class=format!("wa-compare__text {}", kind(passage.kind))>{text}</p>
            {after}
        </div>
    }
}

/// Whether words that went stand right against those that came, so they need a space between.
fn touches(run: &Run, after: Option<&Run>) -> bool {
    let word = |c: char| c.is_alphanumeric();
    run.side == Side::Old
        && run.text.ends_with(word)
        && after.is_some_and(|it| it.side == Side::New && it.text.starts_with(word))
}

const fn state(change: Change, back: bool) -> &'static str {
    match change {
        Change::Same if back => "wa-compare__passage--back",
        Change::Same | Change::MovedAway(_) => "",
        Change::Reworded => "wa-compare__passage--reworded",
        Change::Added => "wa-compare__passage--added",
        Change::Removed => "wa-compare__passage--removed",
        Change::MovedHere(_) => "wa-compare__passage--moved",
    }
}

const fn kind(kind: PassageKind) -> &'static str {
    match kind {
        PassageKind::Text => "",
        PassageKind::Heading(1) => "wa-compare__text--h1",
        PassageKind::Heading(2) => "wa-compare__text--h2",
        PassageKind::Heading(_) => "wa-compare__text--h3",
        PassageKind::Quote => "wa-compare__text--quote",
        PassageKind::Item => "wa-compare__text--item",
        PassageKind::Break => "wa-compare__text--break",
    }
}

/// Words with one look on one side. A line break outside a comment is a paragraph that was
/// split or joined there.
fn run(run: &Run) -> AnyView {
    if run.text.contains('\n') && !run.styles.contains(&Style::Note) {
        let parts = run.text.split('\n').enumerate();
        let side = run.side;
        return parts
            .map(|(at, part)| {
                let cut = (at > 0).then(|| cut(side));
                view! { {cut}{words(part, run)} }
            })
            .collect_view()
            .into_any();
    }
    words(&run.text, run)
}

/// The place where a paragraph was split in two, or two were joined.
fn cut(side: Side) -> impl IntoView {
    if side == Side::Old {
        Either::Left(view! { <span class="wa-compare__cut">"¶ joined"</span>" " })
    } else {
        Either::Right(view! { " "<span class="wa-compare__cut">"¶ split"</span><br /> })
    }
}

/// The words of `run`, marked; the blank space after them is not.
fn words(text: &str, run: &Run) -> AnyView {
    let core = text.trim_end().to_owned();
    let blank = text.get(core.len()..).unwrap_or_default().to_owned();
    if core.is_empty() {
        return blank.into_any();
    }
    let looks: Vec<&str> = run.styles.iter().copied().map(look).collect();
    let inner = if looks.is_empty() {
        Either::Left(core)
    } else {
        Either::Right(view! { <span class=looks.join(" ")>{core}</span> })
    };
    match run.side {
        Side::Both => view! { {inner}{blank} }.into_any(),
        Side::Old => view! { <del>{inner}</del>{blank} }.into_any(),
        Side::New => view! { <ins>{inner}</ins>{blank} }.into_any(),
    }
}

const fn look(style: Style) -> &'static str {
    match style {
        Style::Italic => "wa-compare__i",
        Style::Bold => "wa-compare__b",
        Style::Strike => "wa-compare__s",
        Style::Big => "wa-compare__big",
        Style::Small => "wa-compare__small",
        Style::Note => "wa-compare__note",
    }
}

#[cfg(test)]
mod tests {
    use wa_domain::{Run, Side};

    use super::touches;

    #[test]
    fn only_words_that_would_run_together_get_a_space() {
        let run = |text: &str, side| Run {
            text: text.to_owned(),
            side,
            styles: Vec::new(),
        };
        let came = run("building", Side::New);
        assert!(touches(&run("lantern", Side::Old), Some(&came)));
        assert!(!touches(&run("lantern ", Side::Old), Some(&came)), "spaced");
        assert!(!touches(&run("!", Side::Old), Some(&run("?", Side::New))));
        assert!(!touches(&run("lantern", Side::Old), None), "the end");
        assert!(!touches(&came, Some(&came)), "one side");
    }
}
