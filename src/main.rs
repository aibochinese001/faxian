use leptos::prelude::*;
use serde::Deserialize;
use wasm_bindgen::JsValue;

#[derive(Clone, Deserialize)]
struct Repo {
    full_name: String,
    html_url: String,
    description: Option<String>,
    stargazers_count: u32,
    language: Option<String>,
}

#[derive(Deserialize)]
struct Search {
    items: Vec<Repo>,
}

// 第一版：直接读 GitHub 公开搜索接口（近 30 天新项目按 Star 排序），不含任何密钥
async fn load() -> Result<Vec<Repo>, String> {
    let ms = js_sys::Date::now() - 30.0 * 86_400_000.0;
    let iso: String = js_sys::Date::new(&JsValue::from_f64(ms)).to_iso_string().into();
    let url = format!(
        "https://api.github.com/search/repositories?q=created:>{}&sort=stars&order=desc&per_page=50",
        &iso[..10]
    );
    let res = gloo_net::http::Request::get(&url).send().await.map_err(|e| e.to_string())?;
    if !res.ok() {
        return Err(format!("GitHub 返回 {}", res.status()));
    }
    res.json::<Search>().await.map(|s| s.items).map_err(|e| e.to_string())
}

fn card(r: Repo) -> impl IntoView {
    view! {
        <a class="card" href=r.html_url target="_blank">
            <b>{r.full_name}</b>
            <p>{r.description.unwrap_or_else(|| "暂无介绍".into())}</p>
            <small>{format!("★ {}  {}", r.stargazers_count, r.language.unwrap_or_default())}</small>
        </a>
    }
}

#[component]
fn App() -> impl IntoView {
    let feed = LocalResource::new(load);
    view! {
        <header>"发现"<button on:click=move |_| feed.refetch()>"刷新"</button></header>
        {move || match feed.get() {
            None => view! { <p>"加载中…"</p> }.into_any(),
            Some(Err(e)) => view! { <p>{format!("加载失败：{e}。请稍后点“刷新”。")}</p> }.into_any(),
            Some(Ok(list)) => view! { <main>{list.into_iter().map(card).collect_view()}</main> }.into_any(),
        }}
    }
}

fn main() {
    leptos::mount::mount_to_body(App)
}
