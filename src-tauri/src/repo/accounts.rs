use super::{command, Result};
use reqwest::{blocking::Client, Url};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::Mutex;
use std::{io::Write, process::Stdio, time::Duration};
use zeroize::Zeroizing;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Account {
    pub server: String,
    pub login: String,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct ProjectLink {
    #[serde(default)]
    pub permissions: Option<RepoPermissions>,
    #[serde(default)]
    pub archived: bool,
    pub full_name: String,
    pub clone_url: String,
    #[serde(default)]
    pub private: bool,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct RepoPermissions {
    pub pull: bool,
    pub push: bool,
}
#[derive(Serialize)]
pub struct Page {
    pub account: Account,
    pub repos: Vec<ProjectLink>,
    pub more: bool,
}

pub(crate) fn server(url: &str) -> Result<Url> {
    let address = Url::parse(url).map_err(|_| "Enter the full HTTPS server address.")?;
    if address.scheme() != "https"
        || address.host_str().is_none()
        || !address.username().is_empty()
        || address.password().is_some()
        || address.query().is_some()
        || address.fragment().is_some()
        || address.path() != "/"
        || url.chars().any(char::is_control)
    {
        return Err(
            "Use an HTTPS server address without credentials, paths or query strings.".into(),
        );
    }
    Ok(address)
}

// Use GCM's native prompts. Neither tokens nor API responses containing extra account data
// cross the IPC boundary. Work outside any project so local Git config cannot select a helper.
fn credential(host: &str, login: &str, save: Option<&str>) -> Result<String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut cmd = command(dir.path());
    cmd.env("GIT_CEILING_DIRECTORIES", dir.path())
        .env("GCM_GUI_PROMPT", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if host != "github.com" {
        cmd.args(["-c", "credential.provider=generic"]);
    }
    let mut child = cmd
        .args([
            "credential-manager",
            if save.is_some() { "store" } else { "get" },
        ])
        .spawn()
        .map_err(|_| "Install Git for Windows with Git Credential Manager.")?;
    let mut request = format!("protocol=https\nhost={host}\n");
    if !login.is_empty() {
        request.push_str(&format!("username={login}\n"))
    }
    if let Some(secret) = save {
        request.push_str(&format!("password={secret}\n"))
    }
    request.push('\n');
    child
        .stdin
        .take()
        .unwrap()
        .write_all(request.as_bytes())
        .map_err(|_| "Credential prompt closed.")?;
    let output = child
        .wait_with_output()
        .map_err(|_| "Git Credential Manager did not respond.")?;
    if !output.status.success() {
        return Err("Could not sign in. Check Git Credential Manager and your account.".into());
    }
    if save.is_some() {
        return Ok(String::new());
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(|l| l.strip_prefix("password="))
        .filter(|v| !v.is_empty())
        .map(String::from)
        .ok_or("Sign-in canceled or no credential found.".into())
}
fn validate_login(login: &str) -> Result<()> {
    if login.len() > 254
        || !login
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '@' | '+'))
    {
        return Err("Enter your account name.".into());
    }
    Ok(())
}
#[cfg(windows)]
fn prompt_secret(host: &str, login: &str, kind: &str) -> Result<String> {
    use windows_sys::Win32::Security::Credentials::*;
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    let message = wide(&format!(
        "Enter your Gitea {kind} for {login} on {host} in the password field."
    ));
    let caption = wide("KalaSetu by TPlusPlus · Connect Gitea");
    let target = wide(host);
    let info = CREDUI_INFOW {
        cbSize: std::mem::size_of::<CREDUI_INFOW>() as u32,
        pszCaptionText: caption.as_ptr(),
        pszMessageText: message.as_ptr(),
        ..Default::default()
    };
    let mut username = wide(login);
    username.resize(514, 0);
    let mut password = [0u16; 256];
    let mut save = 0;
    // All UTF-16 buffers remain alive for the call and the lengths include the terminators.
    let result = unsafe {
        CredUIPromptForCredentialsW(
            &info,
            target.as_ptr(),
            std::ptr::null(),
            0,
            username.as_mut_ptr(),
            username.len() as u32,
            password.as_mut_ptr(),
            password.len() as u32,
            &mut save,
            CREDUI_FLAGS_DO_NOT_PERSIST
                | CREDUI_FLAGS_ALWAYS_SHOW_UI
                | CREDUI_FLAGS_GENERIC_CREDENTIALS
                | CREDUI_FLAGS_KEEP_USERNAME,
        )
    };
    let end = password.iter().position(|&c| c == 0).unwrap_or_default();
    let token = String::from_utf16(&password[..end]).unwrap_or_default();
    password.fill(0);
    if result != 0 || token.trim().is_empty() || token.chars().any(char::is_control) {
        return Err("Sign-in cancelled or no value provided.".into());
    }
    Ok(token)
}
#[cfg(not(windows))]
fn prompt_secret(_: &str, _: &str, _: &str) -> Result<String> {
    Err("Use Git Credential Manager on this platform.".into())
}

fn key(workspace: &str, account: &Account) -> String {
    let id = format!(
        "{}\0{}\0{}",
        workspace,
        account.server,
        account.login.to_lowercase()
    );
    format!("KalaSetu/Gitea/{:x}", Sha256::digest(id))
}
#[cfg(windows)]
fn vault(id: &str) -> Result<keyring::Entry> {
    keyring::Entry::new_with_target(id, "KalaSetu", "Gitea")
        .map_err(|_| "Windows Credential Manager is unavailable.".into())
}
static SESSION: Mutex<Option<(String, Zeroizing<String>)>> = Mutex::new(None);
fn remembered(id: &str) -> Result<Option<Zeroizing<String>>> {
    #[cfg(windows)]
    match vault(id)?.get_password() {
        Ok(secret) => Ok(Some(Zeroizing::new(secret))),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err("Cannot read the saved workspace sign-in.".into()),
    }
    #[cfg(not(windows))]
    {
        let _ = id;
        Ok(None)
    }
}
pub fn forget(workspace: &str, account: &Account) -> Result<()> {
    if account.server == "https://github.com" {
        return Ok(());
    }
    let id = key(workspace, account);
    let mut session = SESSION.lock().unwrap();
    if session.as_ref().is_some_and(|(k, _)| k == &id) {
        session.take();
    }
    #[cfg(windows)]
    match vault(&id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => {}
        Err(_) => return Err("Cannot remove the saved workspace sign-in.".into()),
    }
    Ok(())
}
#[derive(Deserialize)]
pub struct Options {
    pub workspace: String,
    pub remember: bool,
    pub method: String,
    pub otp: bool,
}
#[cfg(test)]
fn page_for(account: Account, page: u32, _persist: bool, _reconnect: bool) -> Result<Page> {
    browse(
        account,
        page,
        Options {
            workspace: String::new(),
            remember: false,
            method: "manager".into(),
            otp: false,
        },
    )
}
pub fn browse(account: Account, page: u32, options: Options) -> Result<Page> {
    let base = server(&account.server)?;
    let host = base.origin().ascii_serialization();
    let domain = host.strip_prefix("https://").ok_or("Invalid address")?;
    let github = domain == "github.com";
    if !github && account.login.is_empty() {
        return Err("Enter your Gitea email or username.".into());
    }
    validate_login(&account.login)?;
    let reconnect = options.method == "token";
    if reconnect && github {
        let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
        let mut login = command(temp.path());
        login.args([
            "credential-manager",
            "github",
            "login",
            "--browser",
            "--force",
        ]);
        if !account.login.is_empty() {
            login.args(["--username", &account.login]);
        }
        if !login.output().is_ok_and(|o| o.status.success()) {
            return Err("GitHub sign-in did not finish.".into());
        }
    }
    let normalized = Account {
        server: host.clone(),
        login: account.login.clone(),
    };
    let id = key(&options.workspace, &normalized);
    let secret = if github || options.method == "manager" {
        Zeroizing::new(format!("t:{}", credential(domain, &account.login, None)?))
    } else {
        let saved = if page > 1 {
            SESSION
                .lock()
                .unwrap()
                .as_ref()
                .filter(|(k, _)| k == &id)
                .map(|(_, s)| s.clone())
        } else {
            None
        };
        let saved = if saved.is_none() && options.method == "saved" {
            remembered(&id)?
        } else {
            saved
        };
        match saved {
            Some(v) => v,
            None if reconnect => Zeroizing::new(format!(
                "t:{}",
                prompt_secret(domain, &account.login, "access token")?
            )),
            None => Zeroizing::new(format!(
                "p:{}",
                prompt_secret(domain, &account.login, "password")?
            )),
        }
    };
    let otp = if !github && ((options.otp && secret.starts_with("p:")) || secret.starts_with("o:"))
    {
        let code = Zeroizing::new(prompt_secret(
            domain,
            &account.login,
            "six-digit authenticator code",
        )?);
        if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
            return Err("Enter a six-digit code.".into());
        }
        Some(code)
    } else {
        None
    };
    let api = if github {
        "https://api.github.com".into()
    } else {
        format!("{host}/api/v1")
    };
    let result = query(
        &api,
        &normalized,
        page,
        &secret,
        otp.as_ref().map(|v| v.as_str()),
        options.method == "manager",
    )?;
    if !github {
        let verified = key(&options.workspace, &result.account);
        if page == 1 && options.remember {
            let stored = if otp.is_some() {
                Zeroizing::new(format!("o:{}", &secret[2..]))
            } else {
                secret.clone()
            };
            #[cfg(windows)]
            vault(&verified)?
                .set_password(&stored)
                .map_err(|_| "Signed in, but Windows could not remember this account.")?;
            if otp.is_none() {
                credential(domain, &result.account.login, Some(&secret[2..]))?;
            }
        }
        *SESSION.lock().unwrap() = Some((verified, secret));
    }
    Ok(result)
}
fn query(
    api: &str,
    account: &Account,
    page: u32,
    secret: &str,
    otp: Option<&str>,
    legacy: bool,
) -> Result<Page> {
    let base = server(&account.server)?;
    let host = base.origin().ascii_serialization();
    let github = host == "https://github.com";
    let token = secret
        .get(2..)
        .filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
        .ok_or("Sign in again.")?;
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(25))
        .user_agent(concat!("KalaSetu/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| "HTTPS is unavailable.")?;
    let get = |path: &str, basic: bool| -> Result<reqwest::blocking::Response> {
        let request = client.get(format!("{api}/{path}"));
        let request = if basic {
            let req = request.basic_auth(&account.login, Some(token));
            if let Some(code) = otp {
                req.header("X-Gitea-OTP", code)
            } else {
                req
            }
        } else {
            request.header(
                "Authorization",
                format!(
                    "{} {token}",
                    if github || (token.starts_with("eyJ") && token.matches('.').count() == 2) {
                        "Bearer"
                    } else {
                        "token"
                    }
                ),
            )
        };
        request.send().map_err(|_| {
            "Cannot reach this Git server. Check your connection and HTTPS address.".to_string()
        })
    };
    #[derive(Deserialize)]
    struct User {
        login: String,
        #[serde(default)]
        email: String,
    }
    let mut basic = !github && (secret.starts_with("p:") || secret.starts_with("o:"));
    let mut response = get("user", basic)?;
    if !github && legacy && response.status() == reqwest::StatusCode::UNAUTHORIZED {
        basic = true;
        response = get("user", true)?;
    }
    if !github && response.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err("Sign-in failed. Check your email and password. If your server requires a security code or access token, use Advanced sign-in.".into());
    }
    if !response.status().is_success() {
        return Err(format!(
            "Server returned {}. Check your sign-in and profile access in Git Credential Manager.",
            response.status()
        ));
    }
    let user: User = response
        .json()
        .map_err(|_| "Could not verify this account.")?;
    validate_login(&user.login)?;
    if user.login.is_empty() {
        return Err("Missing account name.".into());
    }
    if !github && account.login.contains('@') && !user.login.eq_ignore_ascii_case(&account.login) {
        if !user.email.eq_ignore_ascii_case(&account.login) {
            #[derive(Deserialize)]
            struct Address {
                email: String,
                verified: bool,
            }
            let verified = get("user/emails", basic)?
                .json::<Vec<Address>>()
                .unwrap_or_default();
            if !verified
                .iter()
                .any(|v| v.verified && v.email.eq_ignore_ascii_case(&account.login))
            {
                return Err("Gitea could not verify this email for the signed-in account. Use your primary email or username.".into());
            }
        }
    } else if !account.login.is_empty() && !user.login.eq_ignore_ascii_case(&account.login) {
        return Err("The signed-in account does not match the selected name.".into());
    }
    let size = 30;
    let params = if github {
        format!("per_page={size}&sort=updated")
    } else {
        format!("limit={size}")
    };
    let response = get(&format!("user/repos?page={}&{params}", page.max(1)), basic)?;
    if !response.status().is_success() {
        return Err(format!(
            "Server returned {}. Check repository access.",
            response.status()
        ));
    }
    let mut repos: Vec<ProjectLink> = response
        .json()
        .map_err(|_| "Could not read the project list.")?;
    let more = repos.len() >= size;
    repos.retain(|r| {
        if r.permissions.as_ref().is_some_and(|p| !p.pull) {
            return false;
        }
        Url::parse(&r.clone_url).is_ok_and(|u| {
            u.origin() == base.origin()
                && u.username().is_empty()
                && u.password().is_none()
                && u.query().is_none()
                && u.fragment().is_none()
        })
    });

    Ok(Page {
        account: Account {
            server: host,
            login: user.login,
        },
        repos,
        more,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Uses a saved Gitea test sign-in. Set KALASETU_GITEA_URL and KALASETU_GITEA_LOGIN."]
    fn gitea_listing() {
        let account = Account {
            server: std::env::var("KALASETU_GITEA_URL").unwrap(),
            login: std::env::var("KALASETU_GITEA_LOGIN").unwrap(),
        };
        let page = page_for(account, 1, false, false).unwrap();
        assert!(page
            .repos
            .iter()
            .all(|p| p.clone_url.starts_with(&page.account.server)));
    }
    #[test]
    fn addresses() {
        assert!(server("https://studio.example:3000").is_ok());
        for url in [
            "http://studio.example",
            "https://user:pass@host",
            "https://host/api",
            "https://host/?token=x",
        ] {
            assert!(server(url).is_err());
        }
        assert!(validate_login("user\nhost=other").is_err())
    }
    #[test]
    #[ignore = "Uses an existing GitHub sign-in to read one page without logging repository names"]
    fn authenticated_listing() {
        let result = page_for(
            Account {
                server: "https://github.com".into(),
                login: std::env::var("KALASETU_TEST_LOGIN").unwrap(),
            },
            1,
            false,
            false,
        )
        .unwrap();
        assert!(!result.repos.is_empty());
        assert!(result
            .repos
            .iter()
            .all(|r| r.clone_url.starts_with("https://github.com/")));
    }
}
pub fn clone_identity(account: &Account, url: &str) -> Result<String> {
    validate_login(&account.login)?;
    let origin = server(&account.server)?.origin();
    let target = Url::parse(url).map_err(|_| "Invalid project address.")?;
    if target.origin() != origin
        || account.login.is_empty()
        || !target.username().is_empty()
        || target.password().is_some()
    {
        return Err("Choose a project from the connected server.".into());
    }
    Ok(format!(
        "credential.{}.username={}",
        origin.ascii_serialization(),
        account.login
    ))
}
#[test]
fn clone_identity_is_scoped_to_the_selected_host() {
    let a = Account {
        login: "artist".into(),
        server: "https://studio.example".into(),
    };
    assert_eq!(
        clone_identity(&a, "https://studio.example/art/film.git").unwrap(),
        "credential.https://studio.example.username=artist"
    );
    assert!(clone_identity(&a, "https://other.example/art/film.git").is_err());
    assert!(clone_identity(&a, "https://studio.example:3443/art/film.git").is_err());
}
#[cfg(test)]
mod sign_in_tests {
    use super::*;
    #[test]
    fn email_resolves_to_username_with_password_and_optional_code() {
        use std::io::{BufRead, BufReader};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/api/v1", listener.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            for body in [
                r#"{"login":"artist","email":"Artist+paint@studio.example"}"#,
                r#"[{"full_name":"team/art","clone_url":"https://studio.example/team/art.git","permissions":{"pull":true,"push":false}},{"full_name":"team/hidden","clone_url":"https://studio.example/team/hidden.git","permissions":{"pull":false,"push":false}},{"full_name":"other","clone_url":"https://wrong.example/repo"}]"#,
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                let headers = BufReader::new(&stream)
                    .lines()
                    .map_while(|l| l.ok())
                    .take_while(|l| !l.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n")
                    .to_lowercase();
                assert!(headers.contains("authorization: basic "));
                assert!(headers.contains("x-gitea-otp: 123456"));
                writeln!(stream,"HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{}",body.len(),body).unwrap();
            }
        });
        let account = Account {
            server: "https://studio.example".into(),
            login: "artist+paint@studio.example".into(),
        };
        validate_login(&account.login).unwrap();
        let result = query(&url, &account, 1, "p:dummy", Some("123456"), false).unwrap();
        handle.join().unwrap();
        assert_eq!(result.account.login, "artist");
        assert_eq!(result.repos.len(), 1);
        assert!(!result.repos[0].permissions.as_ref().unwrap().push);
        assert_ne!(key("One", &result.account), key("Two", &result.account));
        assert_ne!(key("One", &result.account), key("One", &account));
    }
    #[cfg(windows)]
    #[test]
    fn windows_workspace_vault_isolated() {
        let k = format!(
            "test-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
        );
        let a = Account {
            server: "https://test.invalid".into(),
            login: "test-artist".into(),
        };
        let first = key(&k, &a);
        vault(&first)
            .unwrap()
            .set_password("p:fixture-only")
            .unwrap();
        let read = remembered(&first);
        let other = remembered(&key(&(k.clone() + "2"), &a));
        forget(&k, &a).unwrap();
        assert_eq!(read.unwrap().unwrap().as_str(), "p:fixture-only");
        assert!(other.unwrap().is_none() && remembered(&first).unwrap().is_none());
    }
}
