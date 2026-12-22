//! The single dispatcher for every view-to-controller message.

use crate::App;
use crate::app::actions;
use crate::app::load;
use crate::model::Loaded;
use crate::model::page::{Page, Screen};
use crate::ui::state::Action;
use std::rc::Rc;

pub(crate) fn install(app: &App) {
    let tui = app.tui.clone();
    let app = app.clone();
    tui.on_message(move |_cx, action: &Action| handle(&app, action));
}

/// Whether the active provider advertises the capability a command needs.
fn allowed(app: &App, action: &Action) -> bool {
    let capabilities = app.capabilities();
    match action {
        Action::SubmitSearch(_) | Action::ClearSearch => capabilities.search,
        Action::SetHistoryTab(_) => capabilities.history,
        Action::SetMessageTab(_) | Action::SelectThread(_) | Action::SendMessage { .. } => {
            capabilities.messages
        }
        Action::SetMineTab(_) => capabilities.mine,
        Action::SelectFollowing(_) | Action::Unfollow(_) => {
            capabilities.following || capabilities.follow
        }
        Action::SelectFolder(_) => capabilities.favorites,
        Action::LoadHot => capabilities.hot_search,
        Action::SetCommentSort { .. } | Action::AddComment { .. } => capabilities.comments,
        Action::ToggleLike { .. } => capabilities.like,
        Action::Coin { .. } => capabilities.coin,
        Action::ToggleFavorite { .. } => capabilities.favorite,
        Action::ToggleFollow { .. } | Action::SetUserFollowing { .. } => capabilities.follow,
        Action::AddToview { .. } => capabilities.watch_later,
        Action::PlayExternal { .. } | Action::PlaySelected | Action::QueuePlaylist => {
            capabilities.external_play
        }
        _ => true,
    }
}

fn unsupported(app: &App) {
    crate::ui::components::toast::notify(&app.tui, &app.ui, "当前数据源不支持该操作");
}

fn handle(app: &App, action: &Action) {
    if !allowed(app, action) {
        unsupported(app);
        return;
    }
    match action {
        Action::OpenVideo(card) => app.open_video((**card).clone()),
        Action::CloseVideo => app.close_video(),
        Action::OpenUser(author) => app.open_user(author.clone()),
        Action::CloseUser => app.close_user(),
        Action::LoadPage => load::load(app),
        Action::RefreshPage => load::refetch(app),
        Action::GoTo(page) => app.go_to(*page),
        Action::OpenMessage { uid, name } => app.open_message(*uid, name.clone()),

        Action::SubmitSearch(text) => {
            {
                let mut page = app.page.borrow_mut();
                page.keyword = Rc::from(text.as_str());
                page.page_no = 1;
            }
            load::load(app);
        }
        Action::ClearSearch => {
            {
                let mut page = app.page.borrow_mut();
                page.keyword = Rc::from("");
                page.page_no = 1;
            }
            load::load(app);
        }
        Action::SetHistoryTab(index) => {
            app.page.borrow_mut().history_tab = *index;
            load::load(app);
        }
        Action::SetMessageTab(index) => {
            app.page.borrow_mut().message_tab = *index;
            load::load(app);
        }
        Action::SetMineTab(index) => {
            app.page.borrow_mut().mine_tab = *index;
            let loaded = app.page.borrow().last_loaded.clone();
            if let Some(loaded) = loaded
                && matches!(loaded.as_ref(), Loaded::Profile(_))
            {
                load::present(app, &loaded);
            } else {
                load::load(app);
            }
        }
        Action::SelectFollowing(index) => {
            let mid = {
                let page = app.page.borrow();
                match page.last_loaded.as_deref() {
                    Some(Loaded::Following(users, _)) => {
                        users.get(*index).map(|user| user.mid.clone())
                    }
                    _ => None,
                }
            };
            if let Some(mid) = mid {
                {
                    let mut page = app.page.borrow_mut();
                    page.following_mid = Some(Rc::new(mid));
                    page.following_page = 1;
                }
                load::debounce_reload(app, Screen::List(Page::Following));
            }
        }
        Action::SelectFolder(media_id) => {
            {
                let mut page = app.page.borrow_mut();
                page.favorite_media_id = Some(*media_id);
                page.favorite_page = 1;
            }
            load::debounce_reload(app, Screen::List(Page::Favorites));
        }
        Action::SelectThread(talker) => {
            let thread = {
                let page = app.page.borrow();
                match page.last_loaded.as_deref() {
                    Some(Loaded::Messages(threads)) => threads
                        .iter()
                        .find(|thread| thread.talker_id == *talker)
                        .map(crate::model::Thread::of),
                    _ => None,
                }
                .or_else(|| {
                    page.message
                        .as_ref()
                        .filter(|thread| thread.talker == *talker)
                        .map(|thread| (**thread).clone())
                })
            };
            if let Some(thread) = thread {
                app.page.borrow_mut().message = Some(Rc::new(thread));
                load::debounce_reload(app, Screen::List(Page::Messages));
            }
        }
        Action::LoadHot => {
            if let Some(words) = app.load_hot_searches() {
                let view = app.view_context();
                crate::ui::pages::search::fill_hot(&view, words);
                return;
            }
            let backend = app.provider();
            let weak = app.weak();
            let future = async move { backend.hot_searches().await };
            let _ = app.tui.spawn(future, move |_cx, result| {
                if let Ok(words) = result
                    && let Some(base) = weak.upgrade()
                {
                    base.remember_hot_searches(&words);
                    let view = base.view_context();
                    crate::ui::pages::search::fill_hot(&view, words);
                }
            });
        }
        Action::Unfollow(author) => actions::following::unfollow(app, author.clone()),
        Action::SendMessage { talker, text } => actions::messages::send(app, *talker, text),
        Action::PlaySelected => actions::media::play_selected(app),
        Action::QueuePlaylist => actions::media::queue_selected(app),

        Action::SetDetailTab(tab) => app.detail.borrow_mut().tab = *tab,
        Action::SetCommentSort { video, order } => {
            app.detail.borrow_mut().comment_sort = *order;
            crate::app::load::video_extras::refresh_comments_current(app, video, order.is_latest());
        }
        Action::SelectPart(cid) => {
            let mut detail = app.detail.borrow_mut();
            detail.part_cid = Some(*cid);
            detail.position = std::time::Duration::ZERO;
            detail.media = None;
        }
        Action::SetQuality(quality) => app.detail.borrow_mut().quality = *quality,
        Action::PlaybackTick {
            cid,
            playing,
            position,
        } => actions::video::playback_tick(app, *cid, *playing, *position),
        Action::PlaybackOpened(path) => {
            let mut detail = app.detail.borrow_mut();
            detail.media = Some(path.clone());
            detail.playing = true;
        }
        Action::SetPlaying(playing) => app.detail.borrow_mut().playing = *playing,
        Action::ClearPlayback => {
            let mut detail = app.detail.borrow_mut();
            detail.media = None;
            detail.playing = false;
        }
        Action::ToggleLike { video } => actions::video::toggle_like(app, video),
        Action::Coin { video } => actions::video::coin(app, video),
        Action::ToggleFavorite { video } => actions::video::toggle_favorite(app, video),
        Action::ToggleFollow { video, author } => {
            actions::video::toggle_follow(app, video, author);
        }
        Action::SetUserFollowing { author, following } => {
            actions::profile::set_following(app, author.clone(), *following, |base, value| {
                crate::ui::pages::profile::paint_follow_label(&base.ui, base.tui.theme(), value);
            });
        }
        Action::AddToview { video } => actions::video::add_toview(app, video),
        Action::AddComment { video, text } => actions::video::add_comment(app, video, text.clone()),
        Action::PlayExternal {
            video,
            cid,
            quality,
            title,
        } => actions::media::play_external(app, video.as_ref().clone(), *cid, *quality, title),

        Action::SetStyleMode(mode) => app.apply_style_mode(*mode),
        Action::SetTheme(index) => app.apply_theme(*index),
        Action::SetNavPosition(position) => app.apply_nav_position(*position),
        Action::SetTtl(minutes) => app.apply_ttl(*minutes),
        Action::SetMpvBackground(enabled) => app.apply_mpv_background(*enabled),
        Action::SetBorderStyle(kind) => app.apply_border(*kind),
    }
}
