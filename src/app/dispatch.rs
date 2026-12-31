//! The single dispatcher for every view-to-controller message.

use crate::App;
use crate::action::Action;
use crate::app::actions;
use crate::app::load;
use crate::model::Loaded;
use crate::model::page::{Page, Screen};

pub(crate) fn install(app: &App) {
    let tui = app.tui.clone();
    let app = app.clone();
    tui.on_message(move |_cx, action: &Action| handle(&app, action));
}

fn unsupported(app: &App) {
    crate::ui::toast::notify(&app.tui, &app.ui, "当前数据源不支持该操作");
}

fn handle(app: &App, action: &Action) {
    if !action.is_allowed(&app.capabilities()) {
        unsupported(app);
        return;
    }
    match action {
        Action::OpenVideo(card) => app.open_video((**card).clone()),
        Action::CloseVideo => app.close_video(),
        Action::RestoreVideo => app.restore_video(),
        Action::CloseMini => app.close_mini(),
        Action::OpenUser(author) => app.open_user(author.clone()),
        Action::CloseUser => app.close_user(),
        Action::LoadPage => load::load_screen(app),
        Action::RefreshPage => load::refetch_screen(app),
        Action::GoTo(page) => app.go_to(*page),
        Action::OpenMessage { uid, name } => app.open_message(*uid, name.clone()),

        Action::SubmitSearch(text) => {
            app.page.borrow_mut().submit_search(text);
            load::load_screen(app);
        }
        Action::ClearSearch => {
            app.page.borrow_mut().clear_search();
            load::load_screen(app);
        }
        Action::SetHistoryTab(index) => {
            app.page.borrow_mut().set_history_tab(*index);
            load::load_screen(app);
        }
        Action::SetDownloadTab(index) => {
            app.page.borrow_mut().set_download_tab(*index);
            load::load_screen(app);
        }
        Action::SetMessageTab(index) => {
            app.page.borrow_mut().set_message_tab(*index);
            load::load_screen(app);
        }
        Action::SetMineTab(index) => {
            app.page.borrow_mut().set_mine_tab(*index);
            let loaded = app.page.borrow().loaded();
            if let Some(loaded) = loaded
                && matches!(loaded.as_ref(), Loaded::Profile(_))
            {
                load::present(app, &loaded);
            } else {
                load::load_screen(app);
            }
        }
        Action::SelectFollowing(index) => {
            let author = {
                let page = app.page.borrow();
                let loaded = page.loaded();
                match loaded.as_deref() {
                    Some(Loaded::Following(users, _)) => {
                        users.get(*index).map(|user| user.author_id.clone())
                    }
                    _ => None,
                }
            };
            if let Some(author) = author {
                app.page.borrow_mut().select_following(author);
                load::debounce_reload(app, Screen::List(Page::Following));
            }
        }
        Action::SelectFolder(media_id) => {
            app.page.borrow_mut().select_folder(*media_id);
            load::debounce_reload(app, Screen::List(Page::Favorites));
        }
        Action::SelectThread(talker) => {
            let thread = {
                let page = app.page.borrow();
                let loaded = page.loaded();
                let listed = match loaded.as_deref() {
                    Some(Loaded::Messages(threads)) => threads
                        .iter()
                        .find(|thread| thread.talker_id == *talker)
                        .map(crate::model::Thread::from),
                    _ => None,
                };
                listed.or_else(|| {
                    let current = page.message();
                    current
                        .as_deref()
                        .filter(|thread| thread.talker == *talker)
                        .cloned()
                })
            };
            if let Some(thread) = thread {
                app.page.borrow_mut().select_thread(thread);
                load::debounce_reload(app, Screen::List(Page::Messages));
            }
        }
        Action::LoadTrending => {
            if let Some(words) = app.load_trending_searches() {
                let view = app.view_context();
                crate::ui::page::fill_trending(&view, words);
                return;
            }
            let backend = app.provider();
            let weak = app.weak();
            let future = async move { backend.trending_searches().await };
            let _ = app.tui.spawn(future, move |_cx, result| {
                if let Ok(words) = result
                    && let Some(app) = weak.upgrade()
                {
                    app.remember_trending_searches(&words);
                    let view = app.view_context();
                    crate::ui::page::fill_trending(&view, words);
                }
            });
        }
        Action::Unfollow(author) => actions::following::unfollow(app, author.clone()),
        Action::SendMessage { talker, text } => actions::messages::send(app, *talker, text),
        Action::PlaySelected => actions::external::play_selected(app),
        Action::QueuePlaylist => actions::external::queue_selected(app),
        Action::AddDownload(card) => actions::download::add(app, card),
        Action::AddDownloads(cards) => actions::download::add_all(app, cards),
        Action::CancelDownload(id) => actions::download::cancel(app, id),
        Action::DeleteDownload(id) => actions::delete::download(app, id),
        Action::DeleteSelected => actions::delete::selected(app),

        Action::SetDetailTab(tab) => app.detail.borrow_mut().set_tab(*tab),
        Action::SetCommentSort { video, order } => {
            app.detail.borrow_mut().set_comment_sort(*order);
            crate::app::load::video_extras::refresh_comments_current(app, video, order.is_latest());
        }
        Action::SelectPart(cid) => app.detail.borrow_mut().select_part(*cid),
        Action::SetQuality(quality) => app.detail.borrow_mut().set_quality(*quality),
        Action::PlaybackTick {
            cid,
            playing,
            position,
        } => actions::video::playback_tick(app, *cid, *playing, *position),
        Action::PlaybackOpened(path) => app.detail.borrow_mut().playback_opened(path.clone()),
        Action::SetPlaying(playing) => app.detail.borrow_mut().set_playing(*playing),
        Action::PlaybackEnded => actions::video::playback_ended(app),
        Action::SetAutoplayRelated(enabled) => {
            app.detail.borrow_mut().set_autoplay_related(*enabled)
        }
        Action::SetVolume(volume) => app.detail.borrow_mut().set_volume(*volume),
        Action::SetMuted(muted) => app.detail.borrow_mut().set_muted(*muted),
        Action::ClearPlayback => app.detail.borrow_mut().clear_playback(),
        Action::ToggleLike { video } => actions::video::toggle_like(app, video),
        Action::Coin { video } => actions::video::coin(app, video),
        Action::ToggleFavorite { video } => actions::video::toggle_favorite(app, video),
        Action::ToggleFollow { video, author } => {
            actions::video::toggle_follow(app, video, author);
        }
        Action::SetUserFollowing { author, following } => {
            actions::profile::set_following(app, author.clone(), *following, |app, value| {
                crate::ui::page::paint_follow_label(&app.ui, app.tui.theme(), value);
            });
        }
        Action::AddToWatchLater { video } => actions::video::add_to_watch_later(app, video),
        Action::AddComment { video, text } => actions::video::add_comment(app, video, text.clone()),
        Action::PlayExternal {
            video,
            cid,
            quality,
            title,
        } => actions::external::play_external(app, video.as_ref().clone(), *cid, *quality, title),

        Action::SetStyleMode(mode) => app.apply_style_mode(*mode),
        Action::SetTheme(index) => app.apply_theme(*index),
        Action::SetSidebarPosition(position) => app.apply_sidebar_position(*position),
        Action::SetTtl(minutes) => app.apply_ttl(*minutes),
        Action::SetMpvBackground(enabled) => app.apply_mpv_background(*enabled),
        Action::SetDownloadParallel(count) => app.apply_download_parallel(*count),
        Action::SetBorderStyle(kind) => app.apply_border(*kind),
    }
}
