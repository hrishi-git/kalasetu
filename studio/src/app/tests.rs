use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

async fn start(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    format!("http://{addr}")
}
async fn fixture() -> (S, String, Arc<AtomicUsize>) {
    let mode = Arc::new(AtomicUsize::new(0));
    let m = mode.clone();
    let git=start(Router::new()
 .route("/login/oauth/access_token",post(|Form(f):Form<HashMap<String,String>>|async move{
 assert_eq!(f["client_id"],"client");assert_eq!(f["client_secret"],"secret");
 let access=if f["grant_type"]=="authorization_code"{assert_eq!(f["code_verifier"].len(),64);"original"}else{assert_eq!(f["refresh_token"],"refresh");"renewed"};
 Json(json!({"access_token":access,"refresh_token":"refresh"}))
 }))
 .route("/api/v1/user",get(|h:HeaderMap|async move{assert_eq!(h["authorization"],"Bearer original");Json(json!({"id":42,"login":"artist"}))}))
 .route("/api/v1/repos/art/frames",get(move|h:HeaderMap|{
 let mode=m.load(Ordering::SeqCst);async move{
 if mode==2{return StatusCode::NOT_FOUND.into_response()}
 if mode==3&&h["authorization"]!="Bearer renewed"{return StatusCode::UNAUTHORIZED.into_response()}
 Json(json!({"full_name":"art/frames","private":mode!=4,"permissions":{"pull":mode!=5,"push":mode==1}})).into_response()
 }}))).await;
    let s = service(
        Connection::open_in_memory().unwrap(),
        "https://studio.example".into(),
        git,
        vec!["art".into()],
        vec![7],
        &[11; 32],
        "client".into(),
        "secret".into(),
    );
    let addr = start(routes(s.clone())).await;
    (s, addr, mode)
}
async fn sign_in(s: &Service, url: &str) -> (String, String) {
    let res = s.http.get(format!("{url}/login")).send().await.unwrap();
    let flow = res.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let location = Url::parse(res.headers()["location"].to_str().unwrap()).unwrap();
    let args: HashMap<_, _> = location.query_pairs().collect();
    assert_eq!(args["scope"], "read:user read:repository");
    assert_eq!(args["code_challenge_method"], "S256");
    let cb = |state: &str| {
        s.http
            .get(format!("{url}/callback?code=example&state={state}"))
            .header("cookie", &flow)
    };
    assert_eq!(cb("wrong").send().await.unwrap().status(), 403);
    let res = cb(&args["state"]).send().await.unwrap();
    assert_eq!(res.status(), 303);
    let auth = res
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|v| v.to_str().unwrap())
        .find(|v| v.starts_with("__Host-ks="))
        .unwrap();
    assert!(auth.contains("HttpOnly") && auth.contains("Secure"));
    let cookie = auth.split(';').next().unwrap().to_string();
    let csrf = session(
        s,
        &HeaderMap::from_iter([(header::COOKIE, cookie.parse().unwrap())]),
    )
    .ok()
    .unwrap()
    .csrf;
    (cookie, csrf)
}
#[tokio::test]
async fn enrollment_permissions_and_offboarding() {
    let (s, url, mode) = fixture().await;
    let (artist, csrf) = sign_in(&s, &url).await;
    let act = |cookie: &str, key: &str, action: &str, target: &str| {
        s.http
            .post(format!("{url}/action"))
            .header("origin", &s.web)
            .header("cookie", cookie)
            .form(&[
                ("csrf", key),
                ("action", action),
                ("target", target),
                ("repo", "art/frames"),
            ])
    };
    let page = |cookie: &str| s.http.get(&url).header("cookie", cookie);
    assert_eq!(
        act(&artist, &csrf, "offboard", "42")
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    assert_eq!(
        act(&artist, "wrong", "pair", "x")
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    for x in [2, 4, 5] {
        mode.store(x, Ordering::SeqCst);
        assert_eq!(
            act(&artist, &csrf, "pair", "pc")
                .send()
                .await
                .unwrap()
                .status(),
            403
        );
    }
    mode.store(0, Ordering::SeqCst);
    let res = act(&artist, &csrf, "pair", "<desk>").send().await.unwrap();
    let html = res.text().await.unwrap();
    let code = html
        .split("<code>")
        .nth(1)
        .unwrap()
        .split('<')
        .next()
        .unwrap();
    let claim = |project: &str| {
        s.http
            .post(format!("{url}/v1/claim"))
            .json(&json!({"code":code,"remote":format!("{}/art/{project}.git",s.git)}))
    };
    assert_eq!(claim("other").send().await.unwrap().status(), 400);
    let reply: serde_json::Value = claim("frames").send().await.unwrap().json().await.unwrap();
    assert_eq!(reply["write"], false);
    assert_eq!(claim("frames").send().await.unwrap().status(), 400);
    let secret = reply["secret"].as_str().unwrap();
    let pulse = |result: &str| {
        s.http
            .post(format!("{url}/v1/pulse"))
            .bearer_auth(secret)
            .json(&json!({"changes":3,"result":result}))
    };
    let send = async |r: reqwest::RequestBuilder| {
        r.send()
            .await
            .unwrap()
            .json::<serde_json::Value>()
            .await
            .unwrap()
    };
    mode.store(1, Ordering::SeqCst);
    assert_eq!(send(pulse("recycled")).await["write"], true);
    mode.store(2, Ordering::SeqCst);
    assert_eq!(send(pulse("")).await["state"], "paused");
    mode.store(3, Ordering::SeqCst);
    assert_eq!(send(pulse("")).await["state"], "active");
    let body = page(&artist).send().await.unwrap().text().await.unwrap();
    assert!(body.contains("&lt;desk&gt;") && !body.contains("Offboard") && !body.contains(secret));
    db(&s)
        .execute("INSERT INTO users(uid,name) VALUES(7,'admin')", [])
        .unwrap();
    s.sessions.lock().unwrap().insert(
        "admin".into(),
        Session {
            uid: 7,
            name: "admin".into(),
            csrf: "safe".into(),
            until: now() + 100,
        },
    );
    let admin = "__Host-ks=admin";
    assert_eq!(
        act(admin, "safe", "policy", "0")
            .send()
            .await
            .unwrap()
            .status(),
        400
    );
    assert_eq!(
        act(admin, "safe", "policy", "300")
            .send()
            .await
            .unwrap()
            .status(),
        303
    );
    assert_eq!(send(pulse("")).await["ttl"], 300);
    assert_eq!(
        act(admin, "safe", "offboard", "42")
            .send()
            .await
            .unwrap()
            .status(),
        303
    );
    assert_eq!(
        act(&artist, &csrf, "pair", "pc")
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    assert_eq!(send(pulse("")).await["state"], "requested");
    assert_eq!(send(pulse("declined")).await["state"], "declined");
    assert_eq!(
        act(admin, "safe", "cleanup", "1")
            .send()
            .await
            .unwrap()
            .status(),
        303
    );
    assert_eq!(send(pulse("recycled")).await["state"], "recycled");
    let history = page(admin).send().await.unwrap().text().await.unwrap();
    assert!(
        history.contains("Audit log")
            && history.contains("offboard")
            && history.contains("Recycled")
            && !history.contains(secret)
            && !history.contains(code)
    );
    assert_eq!(
        db(&s)
            .query_row("SELECT token IS NULL FROM users WHERE uid=42", [], |r| r
                .get::<_, bool>(
                0
            ))
            .unwrap(),
        true
    );
}
#[tokio::test]
async fn encrypted_grants_and_expiry() {
    let (s, url, _) = fixture().await;
    let (auth, _) = sign_in(&s, &url).await;
    let mut grant: Vec<u8> = db(&s)
        .query_row("SELECT token FROM users WHERE uid=42", [], |r| r.get(0))
        .unwrap();
    assert!(!grant.windows(8).any(|v| v == b"original"));
    assert!(unseal(&s, 99, grant.clone()).is_err());
    grant[14] ^= 1;
    assert!(unseal(&s, 42, grant).is_err());
    s.sessions
        .lock()
        .unwrap()
        .values_mut()
        .for_each(|v| v.until = now() - 1);
    let res = s.http.get(url).header("cookie", auth).send().await.unwrap();
    assert_eq!(res.headers()["cache-control"], "no-store");
    assert!(res.text().await.unwrap().contains("Sign in with Gitea"));
}
