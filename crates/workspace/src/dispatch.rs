//! Routes a request to the handler of its call, by [`Call::NAME`].

use serde_json::Value;
use wa_api::{
    AddMark, AddWord, AllRelations, AllTitles, ApiError, Appearances, Binder, BringBack, Call,
    Capture, ClearDictionary, CompareSnapshot, CompileManuscript, Continuity, CreatePage,
    CutToNote, DeleteCut, DeleteMark, EditMark, EmptyCuts, ExportBackup, ExportCheck,
    ExportMarkdown, FileCapture, FindEchoes, FindToReplace, FreezeDraft, GetBridge, GetCalendar,
    GetDictionary, GetGraph, GetLens, GetPage, GetSheetAsOf, GetStoryBoard, GetTimeline,
    HarvestNames, ImportFiles, LinkMentions, ListConflicts, ListCuts, ListDevices, ListInbox,
    ListLedger, ListMarks, ListRelations, ListSnapshots, ListTrash, LockOthers, LooseEnds,
    ManuscriptDocx, MapGet, MapList, MapRemoveImage, MapSetImage, MergeScenes, MovePage, PageMarks,
    PeekPage, PinOnPage, PinRemove, PinSave, PlaceCut, PurgePage, ReadPages, ReadTrash,
    RefreshPage, RemoveRelation, RemoveWord, ReplaceTicked, Request, RestorePage, RestoreSnapshot,
    RestoreTrash, SaveBody, SaveMeta, SaveRelation, SearchText, SearchTitles, SetBridge,
    SetCalendar, SetLastOpen, SetMarkDone, ShowEchoes, SplitScene, TakeSnapshot, TrashPage,
    UndoBringBack, UndoReplace, UndoRestore, UndoScene, UseCalendar, WeekStats, Wiki, WikiTable,
    WordTotal, decode_args, encode_reply,
};

use crate::calls::{
    backup, compare, conflicts, continuity, cuts, dictionary, echo, facts, find, graph, history,
    inbox, ledger, maps, marks, mentions, names, organize, pages, peek, pins, progress, reading,
    relations, replace, scenes, story, trash,
};
use crate::ctx::Ctx;
use crate::devices;
use crate::tree;

/// Answers `request`; calls the app handles itself are [`ApiError::UnknownCall`].
pub(crate) fn handle(cx: &mut Ctx<'_>, request: &Request) -> Result<Value, ApiError> {
    match request.name.as_str() {
        Binder::NAME => run(request, |Binder| Ok(tree::binder(cx.state))),
        Wiki::NAME => run(request, |Wiki| Ok(pages::wiki(cx.state))),
        WikiTable::NAME => run(request, |c: WikiTable| Ok(pages::table(cx.state, &c.kind))),
        GetPage::NAME => run(request, |c: GetPage| pages::get(cx.state, c.id)),
        CreatePage::NAME => run(request, |c: CreatePage| pages::create(cx, &c)),
        RefreshPage::NAME => run(request, |c: RefreshPage| pages::get(cx.state, c.id)),
        SaveBody::NAME => run(request, |c: SaveBody| pages::save_body(cx, c)),
        SaveMeta::NAME => run(request, |c: SaveMeta| pages::save_meta(cx, c)),
        MovePage::NAME => run(request, |c: MovePage| organize::move_page(cx, &c)),
        TrashPage::NAME => run(request, |c: TrashPage| organize::to_trash(cx, c.id)),
        RestorePage::NAME => run(request, |c: RestorePage| organize::restore(cx, c.id)),
        PurgePage::NAME => run(request, |c: PurgePage| {
            organize::purge(cx, c.id, c.seen.as_deref())
        }),
        AllTitles::NAME => run(request, |AllTitles| Ok(organize::titles(cx.state))),
        PeekPage::NAME => run(request, |c: PeekPage| peek::peek(cx.state, c.id)),
        SearchTitles::NAME => run(request, |c: SearchTitles| Ok(find::titles(cx.state, &c))),
        SearchText::NAME => run(request, |c: SearchText| Ok(find::text(cx.state, &c))),
        LooseEnds::NAME => run(request, |LooseEnds| Ok(find::loose_ends(cx.state))),
        Capture::NAME => run(request, |c: Capture| inbox::capture(cx, c.text)),
        ListInbox::NAME => run(request, |ListInbox| Ok(inbox::list(cx.state))),
        FileCapture::NAME => run(request, |c: FileCapture| inbox::file(cx, &c)),
        TakeSnapshot::NAME => run(request, |c: TakeSnapshot| history::take(cx, c.id, c.label)),
        ListSnapshots::NAME => run(request, |c: ListSnapshots| history::list(cx.state, c.id)),
        RestoreSnapshot::NAME => run(request, |c: RestoreSnapshot| {
            history::restore(cx, c.snapshot)
        }),
        CompareSnapshot::NAME => run(request, |c: CompareSnapshot| compare::read(cx.state, &c)),
        BringBack::NAME => run(request, |c: BringBack| compare::bring_back(cx, &c)),
        UndoBringBack::NAME => run(request, |c: UndoBringBack| compare::undo(cx, &c)),
        FreezeDraft::NAME => run(request, |c: FreezeDraft| history::freeze(cx, &c.label)),
        WeekStats::NAME => run(request, |c: WeekStats| {
            Ok(progress::week(cx, c.utc_offset_minutes))
        }),
        WordTotal::NAME => run(request, |WordTotal| Ok(progress::words(cx.state))),
        GetBridge::NAME => run(request, |GetBridge| Ok(progress::bridge(cx.state))),
        SetBridge::NAME => run(request, |c: SetBridge| {
            progress::set_bridge(cx, c.text, c.page)
        }),
        SetLastOpen::NAME => run(request, |c: SetLastOpen| {
            progress::last_open(cx, c.page, c.cursor)
        }),
        ExportMarkdown::NAME => run(request, |ExportMarkdown| Ok(progress::markdown(cx.state))),
        CompileManuscript::NAME => run(request, |c: CompileManuscript| {
            progress::compile(cx.state, c.root)
        }),
        _ => story_call(cx, request),
    }
}

/// Answers the calendar, timeline and lens calls.
fn story_call(cx: &mut Ctx<'_>, request: &Request) -> Result<Value, ApiError> {
    match request.name.as_str() {
        GetCalendar::NAME => run(request, |GetCalendar| Ok(story::get(cx.state))),
        GetDictionary::NAME => run(request, |GetDictionary| Ok(dictionary::get(cx.state))),
        AddWord::NAME => run(request, |c: AddWord| dictionary::add(cx, &c.word)),
        RemoveWord::NAME => run(request, |c: RemoveWord| dictionary::remove(cx, &c.word)),
        ClearDictionary::NAME => run(request, |ClearDictionary| dictionary::clear(cx)),
        SetCalendar::NAME => run(request, |c: SetCalendar| story::set(cx, c)),
        UseCalendar::NAME => run(request, |c: UseCalendar| story::use_version(cx, c.page)),
        GetTimeline::NAME => run(request, |GetTimeline| Ok(story::timeline(cx.state))),
        GetLens::NAME => run(request, |c: GetLens| story::lens(cx.state, c.id)),
        GetSheetAsOf::NAME => run(request, |c: GetSheetAsOf| {
            facts::as_of(cx.state, c.page, c.scene)
        }),
        GetStoryBoard::NAME => run(request, |GetStoryBoard| Ok(story::board(cx.state))),
        ManuscriptDocx::NAME => run(request, |c: ManuscriptDocx| {
            progress::docx(cx.state, c.root, &c.style)
        }),
        ExportBackup::NAME => run(request, |c: ExportBackup| {
            backup::export(cx.state, &c.scope, cx.now)
        }),
        ExportCheck::NAME => run(request, |c: ExportCheck| {
            Ok(backup::check(cx.state, &c.scope))
        }),
        ImportFiles::NAME => run(request, |c: ImportFiles| backup::import(cx, &c)),
        _ => relation_calls(cx, request),
    }
}

/// Answers the relationship calls; anything else goes on to the mention calls.
fn relation_calls(cx: &mut Ctx<'_>, request: &Request) -> Result<Value, ApiError> {
    match request.name.as_str() {
        ListRelations::NAME => run(request, |c: ListRelations| {
            relations::list(cx.state, c.page)
        }),
        AllRelations::NAME => run(request, |AllRelations| Ok(relations::all(cx.state))),
        SaveRelation::NAME => run(request, |c: SaveRelation| relations::save(cx, c)),
        RemoveRelation::NAME => run(request, |c: RemoveRelation| relations::remove(cx, c.id)),
        _ => mentions_call(cx, request),
    }
}

/// Mentions, the name harvester, the continuity lint and the graph; anything else goes on to the mark calls.
fn mentions_call(cx: &mut Ctx<'_>, request: &Request) -> Result<Value, ApiError> {
    match request.name.as_str() {
        Appearances::NAME => run(request, |c: Appearances| {
            mentions::appearances(cx.state, c.id)
        }),
        LinkMentions::NAME => run(request, |c: LinkMentions| mentions::link(cx, &c)),
        HarvestNames::NAME => run(request, |c: HarvestNames| Ok(names::harvest(cx.state, &c))),
        Continuity::NAME => run(request, |Continuity| Ok(continuity::list(cx.state))),
        FindEchoes::NAME => run(request, |FindEchoes| echo::list(cx.state)),
        ShowEchoes::NAME => run(request, |c: ShowEchoes| Ok(echo::show(cx.state, &c))),
        GetGraph::NAME => run(request, |c: GetGraph| Ok(graph::get(cx.state, &c))),
        _ => mark_calls(cx, request),
    }
}

/// Answers the reading and marking calls; any other name is unknown.
fn mark_calls(cx: &mut Ctx<'_>, request: &Request) -> Result<Value, ApiError> {
    match request.name.as_str() {
        ReadPages::NAME => run(request, |c: ReadPages| reading::pages(cx.state, c.root)),
        ListMarks::NAME => run(request, |ListMarks| Ok(reading::queue(cx.state))),
        ListLedger::NAME => run(request, |ListLedger| Ok(ledger::list(cx.state))),
        ListConflicts::NAME => run(request, |ListConflicts| Ok(conflicts::list(cx.state))),
        PageMarks::NAME => run(request, |c: PageMarks| marks::spans(cx.state, c.id)),
        AddMark::NAME => run(request, |c: AddMark| marks::add(cx, &c)),
        EditMark::NAME => run(request, |c: EditMark| marks::edit(cx, &c)),
        SetMarkDone::NAME => run(request, |c: SetMarkDone| marks::done(cx, &c)),
        DeleteMark::NAME => run(request, |c: DeleteMark| marks::delete(cx, c.id)),
        ListDevices::NAME => run(request, |ListDevices| Ok(devices::list(cx.state))),
        LockOthers::NAME => run(request, |call: LockOthers| {
            devices::lock_others(cx, call.for_passphrase)
        }),
        _ => map_calls(cx, request),
    }
}

/// Answers the map and pin calls; anything else goes on to the split and merge calls.
fn map_calls(cx: &mut Ctx<'_>, request: &Request) -> Result<Value, ApiError> {
    match request.name.as_str() {
        MapList::NAME => run(request, |MapList| Ok(maps::list(cx.state))),
        MapGet::NAME => run(request, |c: MapGet| maps::get(cx.state, c.id)),
        MapSetImage::NAME => run(request, |c: MapSetImage| {
            maps::set_image(cx, c.id, c.base, c.image)
        }),
        MapRemoveImage::NAME => run(request, |c: MapRemoveImage| {
            maps::remove_image(cx, c.id, c.base)
        }),
        PinSave::NAME => run(request, |c: PinSave| pins::save(cx, c)),
        PinRemove::NAME => run(request, |c: PinRemove| pins::remove(cx, c)),
        PinOnPage::NAME => run(request, |c: PinOnPage| Ok(pins::on_page(cx.state, c.page))),
        _ => scene_calls(cx, request),
    }
}

/// Answers the split and merge calls; anything else goes on to the replace calls.
fn scene_calls(cx: &mut Ctx<'_>, request: &Request) -> Result<Value, ApiError> {
    match request.name.as_str() {
        SplitScene::NAME => run(request, |c: SplitScene| scenes::split(cx, &c)),
        MergeScenes::NAME => run(request, |c: MergeScenes| scenes::merge(cx, &c)),
        UndoScene::NAME => run(request, |c: UndoScene| scenes::undo(cx, c.undo)),
        _ => replace_calls(cx, request),
    }
}

/// Answers the replace calls; anything else goes on to the trash calls.
fn replace_calls(cx: &mut Ctx<'_>, request: &Request) -> Result<Value, ApiError> {
    match request.name.as_str() {
        FindToReplace::NAME => run(request, |c: FindToReplace| replace::list(cx.state, &c.what)),
        ReplaceTicked::NAME => run(request, |c: ReplaceTicked| replace::run(cx, &c)),
        UndoReplace::NAME => run(request, |c: UndoReplace| replace::undo(cx, c.undo)),
        _ => trash_calls(cx, request),
    }
}

/// Answers the calls of the trash screen; anything else goes on to the jar's.
fn trash_calls(cx: &mut Ctx<'_>, request: &Request) -> Result<Value, ApiError> {
    match request.name.as_str() {
        ListTrash::NAME => run(request, |ListTrash| Ok(trash::list(cx.state))),
        ReadTrash::NAME => run(request, |c: ReadTrash| {
            trash::read(cx.state, c.id, c.snapshot)
        }),
        RestoreTrash::NAME => run(request, |c: RestoreTrash| trash::restore(cx, c.id)),
        UndoRestore::NAME => run(request, |c: UndoRestore| trash::undo(cx, &c.restored)),
        _ => cut_calls(cx, request),
    }
}

/// Answers the calls of the darlings jar; any other name is unknown.
fn cut_calls(cx: &mut Ctx<'_>, request: &Request) -> Result<Value, ApiError> {
    match request.name.as_str() {
        ListCuts::NAME => run(request, |ListCuts| Ok(cuts::list(cx.state))),
        PlaceCut::NAME => run(request, |c: PlaceCut| cuts::place(cx.state, &c)),
        CutToNote::NAME => run(request, |c: CutToNote| cuts::to_note(cx, c.id)),
        DeleteCut::NAME => run(request, |c: DeleteCut| cuts::delete(cx, c.id)),
        EmptyCuts::NAME => run(request, |EmptyCuts| cuts::empty(cx)),
        other => Err(ApiError::UnknownCall(other.to_owned())),
    }
}

/// Decodes the arguments as `C`, runs `handler`, encodes its reply.
fn run<C: Call>(
    request: &Request,
    handler: impl FnOnce(C) -> Result<C::Reply, ApiError>,
) -> Result<Value, ApiError> {
    let call = decode_args::<C>(request)?;
    encode_reply::<C>(&handler(call)?)
}
