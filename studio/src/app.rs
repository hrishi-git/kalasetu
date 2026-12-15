use axum::{
    extract::{DefaultBodyLimit, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Form, Json, Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::{Client, Url};
use ring::{
    aead, digest,
    rand::{SecureRandom, SystemRandom},
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::HashMap,
    env,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
type S = Arc<Service>;
struct Service {
    db: Mutex<Connection>,
    web: String,
    git: String,
    orgs: Vec<String>,
    admins: Vec<i64>,
    client: String,
    secret: String,
    http: Client,
    key: aead::LessSafeKey,
    locks: Vec<tokio::sync::Mutex<()>>,
    sessions: Mutex<HashMap<String, Session>>,
}
#[derive(Clone)]
struct Session {
    uid: i64,
    name: String,
    csrf: String,
    until: i64,
}
type R<T> = Result<T, ErrMsg>;
struct ErrMsg(StatusCode, &'static str);
const BAD: ErrMsg = ErrMsg(
    StatusCode::BAD_REQUEST,
    "Check the project name and device code, or request another code.",
);
const NO: ErrMsg = ErrMsg(
    StatusCode::FORBIDDEN,
    "Access denied. Sign in again or ask your studio administrator.",
);
const DOWN: ErrMsg = ErrMsg(
    StatusCode::SERVICE_UNAVAILABLE,
    "Studio could not verify access. Please retry later.",
);
impl From<rusqlite::Error> for ErrMsg {
    fn from(_: rusqlite::Error) -> Self {
        DOWN
    }
}
impl From<reqwest::Error> for ErrMsg {
    fn from(_: reqwest::Error) -> Self {
        DOWN
    }
}
impl IntoResponse for ErrMsg {
    fn into_response(self) -> Response {
        (self.0, self.1).into_response()
    }
}
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}
fn random<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    SystemRandom::new().fill(&mut b).unwrap();
    b
}
fn id() -> String {
    hex::encode(random::<32>())
}
fn hash(s: &str) -> String {
    hex::encode(digest::digest(&digest::SHA256, s.as_bytes()))
}
fn valid(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s != "."
        && s != ".."
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}
fn db(s: &Service) -> std::sync::MutexGuard<'_, Connection> {
    s.db.lock().unwrap()
}
fn audit(d: &Connection, uid: i64, action: &str, target: &str) -> R<()> {
    d.execute(
        "INSERT INTO events VALUES(?,?,?,?)",
        params![now(), uid, action, target],
    )?;
    Ok(())
}
fn init(d: &Connection) -> R<()> {
    d.execute_batch("PRAGMA journal_mode=WAL; PRAGMA secure_delete=ON;
 CREATE TABLE IF NOT EXISTS users(uid INTEGER PRIMARY KEY,name TEXT NOT NULL,token BLOB,blocked INTEGER DEFAULT 0);
 CREATE TABLE IF NOT EXISTS codes(k TEXT PRIMARY KEY,uid INTEGER,repo TEXT,label TEXT,expires INTEGER);
 CREATE TABLE IF NOT EXISTS devices(k TEXT PRIMARY KEY,uid INTEGER,repo TEXT,label TEXT,state TEXT,last INTEGER,canwrite INTEGER,changes INTEGER DEFAULT -1);
 CREATE TABLE IF NOT EXISTS events(ts INTEGER,actor INTEGER,action TEXT,target TEXT);
 CREATE TABLE IF NOT EXISTS policy(ttl INTEGER);
 INSERT INTO policy SELECT 86400 WHERE NOT EXISTS(SELECT 1 FROM policy);")?;
    Ok(())
}
fn cookie<'a>(h: &'a HeaderMap, name: &str) -> Option<&'a str> {
    h.get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .filter_map(|x| x.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
}
fn session(s: &Service, h: &HeaderMap) -> R<Session> {
    let a = s
        .sessions
        .lock()
        .unwrap()
        .get(cookie(h, "__Host-ks").ok_or(NO)?)
        .cloned()
        .filter(|a| a.until > now())
        .ok_or(NO)?;
    if blocked(&db(s), a.uid)? {
        return Err(NO);
    }
    Ok(a)
}
fn blocked(d: &Connection, uid: i64) -> R<bool> {
    Ok(d.query_row("SELECT blocked FROM users WHERE uid=?", [uid], |r| r.get(0))?)
}
fn authorize(s: &Service, h: &HeaderMap, csrf: &str) -> R<Session> {
    let a = session(s, h)?;
    if a.csrf != csrf || h.get("origin").and_then(|v| v.to_str().ok()) != Some(&s.web) {
        return Err(NO);
    }
    Ok(a)
}
fn set_cookie(r: &mut Response, k: &str, v: &str, seconds: i64) {
    r.headers_mut().append(
        header::SET_COOKIE,
        format!("{k}={v}; Path=/; Max-Age={seconds}; Secure; HttpOnly; SameSite=Lax")
            .parse()
            .unwrap(),
    );
}
async fn login(State(s): State<S>) -> Response {
    let state = id();
    let verifier = id();
    let challenge = URL_SAFE_NO_PAD.encode(digest::digest(&digest::SHA256, verifier.as_bytes()));
    let mut url = Url::parse(&format!("{}/login/oauth/authorize", s.git)).unwrap();
    url.query_pairs_mut()
        .append_pair("client_id", &s.client)
        .append_pair("redirect_uri", &format!("{}/callback", s.web))
        .append_pair("response_type", "code")
        .append_pair("scope", "read:user read:repository")
        .append_pair("state", &state)
        .append_pair("code_challenge_method", "S256")
        .append_pair("code_challenge", &challenge);
    let mut r = Redirect::to(url.as_str()).into_response();
    set_cookie(&mut r, "__Host-flow", &format!("{state}.{verifier}"), 300);
    r
}
#[derive(Deserialize)]
struct Callback {
    code: String,
    state: String,
}
#[derive(Deserialize, Serialize)]
struct Token {
    access_token: String,
    refresh_token: String,
}
#[derive(Deserialize)]
struct User {
    id: i64,
    login: String,
}
async fn token(s: &Service, mut fields: Vec<(&str, &str)>) -> R<Token> {
    fields.extend([
        ("client_id", s.client.as_str()),
        ("client_secret", s.secret.as_str()),
    ]);
    let res = s
        .http
        .post(format!("{}/login/oauth/access_token", s.git))
        .form(&fields)
        .send()
        .await?;
    if !res.status().is_success() {
        return Err(DOWN);
    }
    Ok(res.json().await?)
}
fn seal(s: &Service, uid: i64, t: &Token) -> R<Vec<u8>> {
    let nonce = random::<12>();
    let mut data = serde_json::to_vec(t).map_err(|_| DOWN)?;
    s.key
        .seal_in_place_append_tag(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(uid.to_be_bytes()),
            &mut data,
        )
        .map_err(|_| DOWN)?;
    let mut output = nonce.to_vec();
    output.extend(data);
    Ok(output)
}
fn unseal(s: &Service, uid: i64, mut data: Vec<u8>) -> R<Token> {
    if data.len() < 12 {
        return Err(DOWN);
    }
    let nonce = aead::Nonce::try_assume_unique_for_key(&data[..12]).map_err(|_| DOWN)?;
    let plain = s
        .key
        .open_in_place(nonce, aead::Aad::from(uid.to_be_bytes()), &mut data[12..])
        .map_err(|_| DOWN)?;
    serde_json::from_slice(plain).map_err(|_| DOWN)
}
async fn callback(State(s): State<S>, h: HeaderMap, Query(q): Query<Callback>) -> R<Response> {
    let (state, verifier) = cookie(&h, "__Host-flow")
        .and_then(|v| v.split_once('.'))
        .ok_or(NO)?;
    if state != q.state || state.len() != 64 || verifier.len() != 64 {
        return Err(NO);
    }
    let t = token(
        &s,
        vec![
            ("grant_type", "authorization_code"),
            ("code", &q.code),
            ("redirect_uri", &format!("{}/callback", s.web)),
            ("code_verifier", verifier),
        ],
    )
    .await?;
    let user: User = s
        .http
        .get(format!("{}/api/v1/user", s.git))
        .bearer_auth(&t.access_token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    if user.id <= 0 || !valid(&user.login) {
        return Err(NO);
    }
    let _guard = s.locks[user.id as usize % 32].lock().await;
    {
        let mut d = db(&s);
        let tx = d.transaction()?;
        if tx.execute("INSERT INTO users(uid,name,token) VALUES(?,?,?) ON CONFLICT(uid) DO UPDATE SET name=excluded.name,token=excluded.token WHERE blocked=0",params![user.id,user.login,seal(&s,user.id,&t)?])?==0{
 audit(&tx,user.id,"Sign-in refused","blocked")?;tx.commit()?;return Err(NO)}
        audit(&tx, user.id, "Signed in", &user.login)?;
        tx.commit()?;
    }
    let sid = id();
    let mut sessions = s.sessions.lock().unwrap();
    sessions.retain(|_, a| a.until > now());
    sessions.insert(
        sid.clone(),
        Session {
            uid: user.id,
            name: user.login,
            csrf: id(),
            until: now() + 3600,
        },
    );
    let mut r = Redirect::to("/").into_response();
    set_cookie(&mut r, "__Host-flow", "", 0);
    set_cookie(&mut r, "__Host-ks", &sid, 3600);
    Ok(r)
}
#[derive(Deserialize)]
struct Repo {
    full_name: String,
    private: bool,
    permissions: Permission,
    #[serde(default)]
    archived: bool,
}
#[derive(Deserialize)]
struct Permission {
    pull: bool,
    push: bool,
}
async fn access(s: &Service, uid: i64, repo: &str) -> R<bool> {
    let (org, name) = repo.split_once('/').ok_or(BAD)?;
    if !valid(org) || !valid(name) || !s.orgs.iter().any(|o| org.eq_ignore_ascii_case(o)) {
        return Err(NO);
    }
    let _guard = s.locks[uid as usize % 32].lock().await;
    let mut t = unseal(
        s,
        uid,
        db(s).query_row(
            "SELECT token FROM users WHERE uid=? AND blocked=0",
            [uid],
            |r| r.get(0),
        )?,
    )?;
    for i in 0..2 {
        let res = s
            .http
            .get(format!("{}/api/v1/repos/{repo}", s.git))
            .bearer_auth(&t.access_token)
            .send()
            .await?;
        match res.status().as_u16() {
            200 => {
                let p: Repo = res.json().await?;
                if !p.permissions.pull || !p.private || !p.full_name.eq_ignore_ascii_case(repo) {
                    return Err(NO);
                }
                return Ok(p.permissions.push && !p.archived);
            }
            401 if i == 0 => {
                t = token(
                    s,
                    vec![
                        ("grant_type", "refresh_token"),
                        ("refresh_token", &t.refresh_token),
                    ],
                )
                .await?;
                if db(s).execute(
                    "UPDATE users SET token=? WHERE uid=? AND blocked=0",
                    params![seal(s, uid, &t)?, uid],
                )? != 1
                {
                    return Err(NO);
                }
            }
            403 | 404 => return Err(NO),
            _ => return Err(DOWN),
        }
    }
    Err(DOWN)
}

#[derive(Deserialize)]
struct Action {
    csrf: String,
    action: String,
    #[serde(default)]
    target: String,
    #[serde(default)]
    repo: String,
}
async fn act(State(s): State<S>, h: HeaderMap, Form(f): Form<Action>) -> R<Response> {
    let a = authorize(&s, &h, &f.csrf)?;
    if f.action == "logout" {
        s.sessions
            .lock()
            .unwrap()
            .remove(cookie(&h, "__Host-ks").ok_or(NO)?);
        let mut res = Redirect::to("/").into_response();
        set_cookie(&mut res, "__Host-ks", "", 0);
        return Ok(res);
    }
    if f.action == "pair" {
        if f.target.trim().is_empty()
            || f.target.len() > 60
            || f.target.chars().any(char::is_control)
        {
            return Err(BAD);
        }
        let repo = f.repo.trim().trim_end_matches(".git");
        access(&s, a.uid, repo).await?;
        let code = hex::encode(random::<16>());
        let mut d = db(&s);
        let tx = d.transaction()?;
        if blocked(&tx, a.uid)? {
            return Err(NO);
        }
        tx.execute(
            "DELETE FROM codes WHERE expires<=? OR uid=?",
            params![now(), a.uid],
        )?;
        tx.execute(
            "INSERT INTO codes VALUES(?,?,?,?,?)",
            params![hash(&code), a.uid, repo, f.target, now() + 300],
        )?;
        audit(&tx, a.uid, "Created enrollment code", repo)?;
        tx.commit()?;
        return Ok(page(format!("<h1>Connect this copy</h1><p>Open <strong>{}</strong> in KalaSetu, then choose Studio. Enter this Studio address and your one-time code within five minutes.</p><section><p>{}</p><code>{code}</code></section><p>Keep your code private. Only use it on your own device.</p><a href='/'>Back to Studio</a>",esc(repo),s.web)).into_response());
    }
    if !s.admins.contains(&a.uid) {
        return Err(NO);
    }
    let mut d = db(&s);
    let tx = d.transaction()?;
    let n=match f.action.as_str(){
 "policy"=>{
 let ttl:i64=f.target.parse().map_err(|_|BAD)?;
 if ![300,14400,86400,604800].contains(&ttl){return Err(BAD)}
 tx.execute("UPDATE policy SET ttl=?",[ttl])?},
 "cleanup"=>tx.execute("UPDATE devices SET state='requested' WHERE rowid=? AND state IN ('active','paused','blocked','declined')",[&f.target])?,
 "pause"=>tx.execute("UPDATE devices SET state='blocked' WHERE rowid=? AND state IN ('active','paused')",[&f.target])?,
 "restore"|"offboard"=>{
 let uid:i64=f.target.parse().map_err(|_|BAD)?;
 if s.admins.contains(&uid){return Err(NO)}
 if f.action=="offboard"{
 tx.execute("DELETE FROM codes WHERE uid=?",[uid])?;
 tx.execute("UPDATE devices SET state='requested' WHERE uid=? AND state!='recycled'",[uid])?;
 tx.execute("UPDATE users SET token=NULL,blocked=1 WHERE uid=? AND blocked=0",[uid])?
 }else{tx.execute("UPDATE users SET blocked=0 WHERE uid=? AND blocked=1",[uid])?}},
 _=>return Err(BAD)};
    if n != 1 {
        return Err(BAD);
    }
    audit(&tx, a.uid, &f.action, &f.target)?;
    tx.commit()?;
    drop(d);
    if f.action == "offboard" {
        s.sessions
            .lock()
            .unwrap()
            .retain(|_, v| v.uid.to_string() != f.target)
    }
    Ok(Redirect::to("/").into_response())
}
#[derive(Deserialize)]
struct Claim {
    code: String,
    remote: String,
}
async fn claim(State(s): State<S>, Json(c): Json<Claim>) -> R<Json<serde_json::Value>> {
    let k = hash(&c.code);
    let (uid, repo, label): (i64, String, String) = db(&s)
        .query_row(
            "SELECT uid,repo,label FROM codes WHERE k=? AND expires>?",
            params![k, now()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or(BAD)?;
    if !c
        .remote
        .trim_end_matches(".git")
        .eq_ignore_ascii_case(&format!("{}/{repo}", s.git))
    {
        return Err(BAD);
    }
    let write = access(&s, uid, &repo).await?;
    let mut d = db(&s);
    let tx = d.transaction()?;
    if blocked(&tx, uid)?
        || tx.execute(
            "DELETE FROM codes WHERE k=? AND expires>?",
            params![k, now()],
        )? != 1
    {
        return Err(NO);
    }
    let secret = id();
    tx.execute(
        "INSERT INTO devices(k,uid,repo,label,state,last,canwrite) VALUES(?,?,?,?,'active',?,?)",
        params![hash(&secret), uid, repo, label, now(), write],
    )?;
    let number = tx.last_insert_rowid();
    audit(&tx, uid, "Enrolled", &format!("#{number} {repo}"))?;
    let ttl: i64 = tx.query_row("SELECT ttl FROM policy", [], |r| r.get(0))?;
    tx.commit()?;
    Ok(Json(
        json!({"secret":secret,"state":"active","write":write,"ttl":ttl}),
    ))
}
#[derive(Deserialize)]
struct Pulse {
    #[serde(default)]
    result: String,
    changes: Option<i64>,
}
async fn pulse(
    State(s): State<S>,
    h: HeaderMap,
    Json(p): Json<Pulse>,
) -> R<Json<serde_json::Value>> {
    let k = hash(
        h.get(header::AUTHORIZATION)
            .and_then(|a| a.to_str().ok()?.strip_prefix("Bearer "))
            .ok_or(NO)?,
    );
    let (uid, repo, state): (i64, String, String) = db(&s)
        .query_row("SELECT uid,repo,state FROM devices WHERE k=?", [&k], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?
        .ok_or(NO)?;
    let permission = if matches!(state.as_str(), "active" | "paused") {
        match access(&s, uid, &repo).await {
            Ok(w) => Some(w),
            Err(ErrMsg(StatusCode::FORBIDDEN, _)) => None,
            Err(e) => return Err(e),
        }
    } else {
        None
    };
    let mut d = db(&s);
    let tx = d.transaction()?;
    let (number, old, prev): (i64, String, bool) = tx.query_row(
        "SELECT rowid,state,canwrite FROM devices WHERE k=?",
        [&k],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let next = match old.as_str() {
        "active" | "paused" => {
            if permission.is_some() && !blocked(&tx, uid)? {
                "active"
            } else {
                "paused"
            }
        }
        "requested" if matches!(p.result.as_str(), "declined" | "recycled") => &p.result,
        _ => old.as_str(),
    };
    let write = next == "active" && permission == Some(true);
    tx.execute(
        "UPDATE devices SET last=?,state=?,canwrite=?,changes=COALESCE(?,changes) WHERE k=?",
        params![now(), next, write, p.changes, k],
    )?;
    if old != next || prev != write {
        audit(&tx, uid, next, &format!("#{number} {repo} write={write}"))?;
    }
    let ttl: i64 = tx.query_row("SELECT ttl FROM policy", [], |r| r.get(0))?;
    tx.commit()?;
    Ok(Json(json!({"state":next,"write":write,"ttl":ttl})))
}
#[cfg(test)]
mod tests;
mod web;
use web::{esc, page};
fn routes(s: S) -> Router {
    Router::new().route("/",get(web::home)).route("/login",get(login)).route("/callback",get(callback))
 .route("/action",post(act)).route("/v1/claim",post(claim)).route("/v1/pulse",post(pulse))
 .route("/health",get(||async{"ok"}))
 .layer(DefaultBodyLimit::max(4096))
 .layer(axum::middleware::map_response(|mut r:Response|async move{
 for (k,v) in [("cache-control","no-store"),("referrer-policy","no-referrer"),("content-security-policy","default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'"),("x-content-type-options","nosniff")]{r.headers_mut().insert(k,v.parse().unwrap());}r
 })).with_state(s)
}
fn required(name: &str) -> String {
    env::var(name)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| panic!("Set {name}"))
}
fn origin(name: &str) -> String {
    let raw = required(name);
    let u = Url::parse(&raw).expect("Invalid origin");
    assert!(
        u.scheme() == "https" && u.origin().ascii_serialization() == raw,
        "Use an HTTPS origin without a trailing slash for {name}"
    );
    raw
}
fn service(
    d: Connection,
    web: String,
    git: String,
    orgs: Vec<String>,
    admins: Vec<i64>,
    key: &[u8],
    client: String,
    secret: String,
) -> S {
    assert!(orgs.iter().all(|v| valid(v)) && admins.iter().all(|i| *i > 0));
    init(&d).ok().expect("Unable to initialize Studio database");
    Arc::new(Service {
        db: Mutex::new(d),
        web,
        git,
        orgs,
        admins,
        client,
        secret,
        http: Client::builder()
            .timeout(Duration::from_secs(12))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap(),
        key: aead::LessSafeKey::new(
            aead::UnboundKey::new(&aead::AES_256_GCM, key).expect("Use a 32-byte key"),
        ),
        locks: (0..32).map(|_| tokio::sync::Mutex::new(())).collect(),
        sessions: Mutex::new(HashMap::new()),
    })
}
pub async fn serve() {
    if env::args().nth(1).as_deref() == Some("health") {
        let ok = reqwest::get("http://127.0.0.1:8080/health")
            .await
            .is_ok_and(|r| r.status().is_success());
        std::process::exit(if ok { 0 } else { 1 })
    }
    let s = service(
        Connection::open(env::var("STUDIO_DB").unwrap_or_else(|_| "studio.sqlite".into())).unwrap(),
        origin("STUDIO_URL"),
        origin("GITEA_URL"),
        required("GITEA_ORGS")
            .split(',')
            .map(|s| s.trim().to_owned())
            .collect(),
        required("ADMIN_IDS")
            .split(',')
            .map(|s| s.trim().parse().expect("Use numeric Gitea user IDs"))
            .collect(),
        &hex::decode(required("STUDIO_KEY")).expect("Use hex"),
        required("GITEA_CLIENT_ID"),
        required("GITEA_CLIENT_SECRET"),
    );
    let listener = tokio::net::TcpListener::bind(
        env::var("STUDIO_BIND").unwrap_or_else(|_| "127.0.0.1:8080".into()),
    )
    .await
    .unwrap();
    println!(
        "KalaSetu Studio 0.11.5 listening on {}",
        listener.local_addr().unwrap()
    );
    axum::serve(listener, routes(s)).await.unwrap()
}
