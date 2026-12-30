use gloo_storage::{LocalStorage, Storage};
use leptos::prelude::*;
use serde::{de::DeserializeOwned, Deserialize, Serialize};

const API: &str = "https://faxian.yunzhi.dev/api";
const TABS: [(&str, &str, &str); 4] = [("home", "发现", "◎"), ("pick", "精选", "✦"), ("search", "搜索", "⌕"), ("fav", "收藏", "♡")];
const SORTS: [(&str, &str); 3] = [("up", "飙升"), ("hot", "热门"), ("new", "最新")];
const CATS: [(&str, &str); 14] = [("", "全部"), ("ai", "AI"), ("web", "Web"), ("dev", "开发工具"), ("mobile", "移动"), ("data", "数据库"), ("sec", "安全"), ("ops", "自托管"), ("edu", "教育"), ("game", "游戏"), ("shop", "电商"), ("fin", "金融"), ("health", "医疗"), ("design", "设计")];

#[derive(Clone, Serialize, Deserialize)]
struct Repo {
    full_name: String,
    html_url: String,
    description: Option<String>,
    language: Option<String>,
    stars: u32,
    delta: Option<i32>,
    zh: Option<String>,
}

#[derive(Clone, Deserialize)]
struct Issue {
    title: String,
    html_url: String,
}

#[derive(Clone, Deserialize)]
struct Detail {
    zh: Option<String>,
    readme: Option<String>,
    readme_url: Option<String>,
    issues: Vec<Issue>,
}

async fn get<T: DeserializeOwned>(url: String) -> Result<T, String> {
    let res = gloo_net::http::Request::get(&url).send().await.map_err(|e| e.to_string())?;
    if !res.ok() {
        return Err(format!("服务器返回 {}", res.status()));
    }
    res.json::<T>().await.map_err(|e| e.to_string())
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn cards(list: Vec<Repo>, open: RwSignal<Option<Repo>>) -> impl IntoView {
    list.into_iter()
        .map(|r| {
            let picked = r.clone();
            let text = r.zh.or(r.description).unwrap_or_else(|| "暂无介绍".into());
            let up = r.delta.map(|d| format!("  今日 +{d}")).unwrap_or_default();
            let stars = if r.stars > 0 { format!("★ {}{}", r.stars, up) } else { "官方精选".to_string() };
            view! {
                <div class="card" on:click=move |_| open.set(Some(picked.clone()))>
                    <b>{r.full_name}</b>
                    <p>{text}</p>
                    <small>{stars}</small>
                </div>
            }
        })
        .collect_view()
}

#[component]
fn Page(repo: Repo, open: RwSignal<Option<Repo>>, favs: RwSignal<Vec<Repo>>) -> impl IntoView {
    let url = format!("{API}/detail?repo={}", encode(&repo.full_name));
    let detail = LocalResource::new(move || get::<Detail>(url.clone()));
    let name = repo.full_name.clone();
    let saved = move || favs.with(|f| f.iter().any(|x| x.full_name == name));
    let item = repo.clone();
    let toggle = move |_| {
        favs.update(|f| {
            let before = f.len();
            f.retain(|x| x.full_name != item.full_name);
            if f.len() == before {
                f.insert(0, item.clone());
            }
            let _ = LocalStorage::set("fav", &*f);
        })
    };
    view! {
        <div id="detail">
            <button id="back" on:click=move |_| open.set(None)>"‹ 返回"</button>" "
            <button on:click=toggle>{move || if saved() { "取消收藏" } else { "收藏" }}</button>
            <h2>{repo.full_name.clone()}</h2>
            <p>{repo.description.clone()}</p>
            {move || match detail.get() {
                None => view! { <p>"加载中…"</p> }.into_any(),
                Some(Err(e)) => view! { <p>{format!("加载失败：{e}")}</p> }.into_any(),
                Some(Ok(d)) => view! {
                    {d.zh.map(|t| view! { <h3>"中文简介"</h3> <p>{t}</p> })}
                    {d.readme.map(|t| view! { <h3>"中文说明（项目自带）"</h3> <p style="white-space:pre-wrap">{t}</p> })}
                    {d.readme_url.map(|u| view! { <p><a href=u target="_blank">"查看完整中文说明"</a></p> })}
                    {(!d.issues.is_empty()).then(|| view! { <h3>"热门 Issue"</h3> })}
                    {d.issues.into_iter().map(|i| view! { <p><a href=i.html_url target="_blank">{i.title}</a></p> }).collect_view()}
                }.into_any(),
            }}
            <p><a href=repo.html_url.clone() target="_blank">"打开项目主页"</a></p>
        </div>
    }
}

#[derive(Clone, Copy)]
struct Feed {
    tab: RwSignal<&'static str>,
    sort: RwSignal<&'static str>,
    cat: RwSignal<&'static str>,
    query: RwSignal<String>,
    items: RwSignal<Vec<Repo>>,
    page: RwSignal<u32>,
    loading: RwSignal<bool>,
    done: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    round: RwSignal<u32>,
}

impl Feed {
    // 切换栏目、分类或刷新时从第一页开始
    fn reset(self) {
        self.round.update_untracked(|r| *r += 1);
        self.items.set(Vec::new());
        self.page.set(0);
        self.loading.set(false);
        self.done.set(false);
        self.error.set(None);
        self.more();
    }

    fn more(self) {
        if self.loading.get_untracked() || self.done.get_untracked() {
            return;
        }
        let tab = self.tab.get_untracked();
        let query = self.query.get_untracked();
        let page = self.page.get_untracked() + 1;
        let url = match tab {
            "home" => format!("{API}/feed?tab={}&cat={}&page={page}", self.sort.get_untracked(), self.cat.get_untracked()),
            "pick" => format!("{API}/feed?tab=pick"),
            "search" if !query.is_empty() => format!("{API}/search?q={}", encode(&query)),
            _ => return,
        };
        let round = self.round.get_untracked();
        self.loading.set(true);
        self.error.set(None);
        leptos::task::spawn_local(async move {
            let result = get::<Vec<Repo>>(url).await;
            // 期间切换过栏目，丢弃旧结果
            if self.round.get_untracked() != round {
                return;
            }
            self.loading.set(false);
            match result {
                Ok(list) => {
                    if list.is_empty() || tab != "home" {
                        self.done.set(true);
                    }
                    self.page.set(page);
                    self.items.update(|all| {
                        for r in list {
                            if !all.iter().any(|x| x.full_name == r.full_name) {
                                all.push(r);
                            }
                        }
                    });
                }
                Err(e) => self.error.set(Some(e)),
            }
        });
    }
}

#[component]
fn App() -> impl IntoView {
    let f = Feed {
        tab: RwSignal::new("home"),
        sort: RwSignal::new("up"),
        cat: RwSignal::new(""),
        query: RwSignal::new(String::new()),
        items: RwSignal::new(Vec::new()),
        page: RwSignal::new(0),
        loading: RwSignal::new(false),
        done: RwSignal::new(false),
        error: RwSignal::new(None),
        round: RwSignal::new(0),
    };
    let input = RwSignal::new(String::new());
    let favs = RwSignal::new(LocalStorage::get::<Vec<Repo>>("fav").unwrap_or_default());
    let open = RwSignal::new(None::<Repo>);
    f.reset();
    view! {
        <header>
            <span>"发现"</span>
            <button on:click=move |_| f.reset()>"刷新"</button>
        </header>
        {move || (f.tab.get() == "home").then(|| view! {
            <div class="row seg">
                {SORTS.into_iter().map(|(key, label)| view! {
                    <button class:on=move || f.sort.get() == key on:click=move |_| { f.sort.set(key); f.reset(); }>{label}</button>
                }).collect_view()}
            </div>
            <div class="row">
                {CATS.into_iter().map(|(key, label)| view! {
                    <button class:on=move || f.cat.get() == key on:click=move |_| { f.cat.set(key); f.reset(); }>{label}</button>
                }).collect_view()}
            </div>
        })}
        {move || (f.tab.get() == "search").then(|| view! {
            <form on:submit=move |e| {
                e.prevent_default();
                f.query.set(input.get().trim().to_string());
                f.reset();
            }>
                <input type="search" placeholder="搜索开源项目" prop:value=move || input.get()
                    on:input=move |e| input.set(event_target_value(&e)) />
                <button type="submit">"搜索"</button>
            </form>
        })}
        <main>
            {move || {
                let list = if f.tab.get() == "fav" { favs.get() } else { f.items.get() };
                cards(list, open)
            }}
        </main>
        {move || {
            let tab = f.tab.get();
            if tab == "fav" {
                favs.with(|l| l.is_empty()).then(|| view! { <p class="tip">"还没有收藏"</p> }).into_any()
            } else if f.loading.get() {
                view! { <p class="tip">"加载中…"</p> }.into_any()
            } else if let Some(e) = f.error.get() {
                view! { <p class="tip">{format!("加载失败：{e}")}</p> <p class="tip"><button on:click=move |_| f.more()>"重试"</button></p> }.into_any()
            } else if tab == "search" && f.query.with(|q| q.is_empty()) {
                view! { <p class="tip">"输入关键词搜索 GitHub 项目"</p> }.into_any()
            } else if f.items.with(|l| l.is_empty()) {
                view! { <p class="tip">"这里还没有内容"</p> }.into_any()
            } else if f.done.get() {
                view! { <p class="tip">"到底了"</p> }.into_any()
            } else {
                view! { <p class="tip"><button id="more" on:click=move |_| f.more()>"加载更多"</button></p> }.into_any()
            }
        }}
        <footer>
            {TABS.into_iter().map(|(key, label, icon)| view! {
                <button class:on=move || f.tab.get() == key on:click=move |_| {
                    if f.tab.get_untracked() != key {
                        f.tab.set(key);
                        f.reset();
                    }
                }><i>{icon}</i>{label}</button>
            }).collect_view()}
        </footer>
        {move || open.get().map(|repo| view! { <Page repo open favs /> })}
    }
}

fn main() {
    leptos::mount::mount_to_body(App)
}
