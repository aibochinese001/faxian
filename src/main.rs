use gloo_storage::{LocalStorage, Storage};
use leptos::prelude::*;
use serde::{de::DeserializeOwned, Deserialize, Serialize};

const API: &str = "https://faxian.yunzhi.dev/api";
const TABS: [(&str, &str); 5] = [("pick", "精选"), ("up", "飙升"), ("hot", "热门"), ("new", "最新"), ("fav", "收藏")];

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
    pain: Option<String>,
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
        <div style="position:fixed;inset:0;overflow:auto;background:#f5f6fa;padding:calc(env(safe-area-inset-top) + 12px) 16px 32px">
            <button on:click=move |_| open.set(None)>"返回"</button>" "
            <button on:click=toggle>{move || if saved() { "取消收藏" } else { "收藏" }}</button>
            <h2>{repo.full_name.clone()}</h2>
            <p>{repo.description.clone()}</p>
            {move || match detail.get() {
                None => view! { <p>"加载中…"</p> }.into_any(),
                Some(Err(e)) => view! { <p>{format!("加载失败：{e}")}</p> }.into_any(),
                Some(Ok(d)) => view! {
                    {d.zh.map(|t| view! { <h3>"推荐介绍"</h3> <p>{t}</p> })}
                    {d.pain.map(|t| view! { <h3>"解决什么痛点"</h3> <p>{t}</p> })}
                    {(!d.issues.is_empty()).then(|| view! { <h3>"热门 Issue"</h3> })}
                    {d.issues.into_iter().map(|i| view! { <p><a href=i.html_url target="_blank">{i.title}</a></p> }).collect_view()}
                }.into_any(),
            }}
            <p><a href=repo.html_url.clone() target="_blank">"打开项目主页"</a></p>
        </div>
    }
}

#[component]
fn App() -> impl IntoView {
    let tab = RwSignal::new("pick");
    let input = RwSignal::new(String::new());
    let query = RwSignal::new(String::new());
    let feed = LocalResource::new(move || {
        let q = query.get();
        let url = if q.is_empty() {
            format!("{API}/feed?tab={}", tab.get())
        } else {
            format!("{API}/search?q={}", encode(&q))
        };
        get::<Vec<Repo>>(url)
    });
    let favs = RwSignal::new(LocalStorage::get::<Vec<Repo>>("fav").unwrap_or_default());
    let open = RwSignal::new(None::<Repo>);
    view! {
        <header>
            "发现"
            <button on:click=move |_| feed.refetch()>"刷新"</button>
        </header>
        <form on:submit=move |e| {
            e.prevent_default();
            query.set(input.get().trim().to_string());
        }>
            <input type="search" placeholder="搜索开源项目" prop:value=move || input.get()
                on:input=move |e| input.set(event_target_value(&e)) />
            <button type="submit">"搜索"</button>
        </form>
        <nav>
            {TABS.into_iter().map(|(key, label)| view! {
                <button
                    class:on=move || query.with(|q| q.is_empty()) && tab.get() == key
                    on:click=move |_| {
                        input.set(String::new());
                        query.set(String::new());
                        tab.set(key);
                    }>{label}</button>
            }).collect_view()}
        </nav>
        {move || if tab.get() == "fav" && query.with(|q| q.is_empty()) {
            view! { <main>{cards(favs.get(), open)}</main> }.into_any()
        } else {
            match feed.get() {
                None => view! { <p>"加载中…"</p> }.into_any(),
                Some(Err(e)) => view! { <p>{format!("加载失败：{e}。请稍后点“刷新”。")}</p> }.into_any(),
                Some(Ok(list)) if list.is_empty() => view! { <p>"这里还没有内容"</p> }.into_any(),
                Some(Ok(list)) => view! { <main>{cards(list, open)}</main> }.into_any(),
            }
        }}
        {move || open.get().map(|repo| view! { <Page repo open favs /> })}
    }
}

fn main() {
    leptos::mount::mount_to_body(App)
}
