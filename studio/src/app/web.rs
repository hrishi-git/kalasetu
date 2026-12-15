use super::*;
use std::fmt::Write;
pub(super) fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
pub(super) fn page(body: String) -> Html<String> {
    Html(include_str!("shell.html").replace("{{body}}", &body))
}
fn form(a: &Session, action: &str, target: &str, label: &str) -> String {
    format!("<form method=post action=/action><input type=hidden name=csrf value='{}'><input type=hidden name=action value='{action}'><input type=hidden name=target value='{target}'><button>{label}</button></form>",a.csrf)
}
fn stamp(t: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(t)
        .unwrap()
        .to_string()
        .chars()
        .take(19)
        .collect()
}
pub(super) async fn home(State(s): State<S>, h: HeaderMap) -> R<Html<String>> {
    let Ok(a) = session(&s, &h) else {
        return Ok(page(format!("<section><small>STUDIO ACCESS</small><h1>Welcome to KalaSetu</h1><p>Use your existing Gitea account at {} to connect your project.</p><a class=primary href=/login>Sign in with Gitea →</a></section>",s.git)));
    };
    let admin = s.admins.contains(&a.uid);
    let d = db(&s);
    let ttl: i64 = d.query_row("SELECT ttl FROM policy", [], |r| r.get(0))?;
    let mut body=format!("<header><div><small>{} · GITEA #{}</small><h1>{}</h1></div>{}</header><section><h2>Connect a project</h2><p>Choose a private repository in {}. Studio checks access with Gitea and records the device name, last check-in and local change count. Access expires after {} minutes offline. Cleanup requires confirmation on the device.</p><form method=post action=/action><input type=hidden name=csrf value='{}'><input type=hidden name=action value=pair><label>Gitea project<input required name=repo placeholder='team/project' maxlength=201></label><label>Device name<input required name=target placeholder='Art workstation' maxlength=60></label><button class=primary>Create connection code</button></form></section>",esc(&a.name),a.uid,if admin{"Studio administration"}else{"My projects"},form(&a,"logout","","Sign out"),s.orgs.join(", "),ttl/60,a.csrf);
    body.push_str("<h2>Managed copies</h2><div class=scroll role=region aria-label='Managed copies' tabindex=0><table><thead><tr>");
    for name in [
        "Artist",
        "Device / project",
        "Status",
        "Last seen · UTC",
        "Local changes",
        "Actions",
    ] {
        write!(body, "<th scope=col>{name}</th>").unwrap()
    }
    body.push_str("</tr></thead><tbody>");
    let mut q=d.prepare("SELECT d.rowid,u.name,d.label,d.repo,d.state,d.last,d.changes,d.canwrite FROM devices d JOIN users u ON d.uid=u.uid WHERE ? OR d.uid=? ORDER BY d.last DESC")?;
    let mut rows = q.query(params![admin, a.uid])?;
    let mut count = 0;
    while let Some(r) = rows.next()? {
        count += 1;
        let id = r.get::<_, i64>(0)?.to_string();
        let state: String = r.get(4)?;
        let changes: i64 = r.get(6)?;
        let status = match state.as_str() {
            "active" if r.get(7)? => "Can share",
            "active" => "Read only",
            "requested" => "Cleanup pending",
            "declined" => "Cleanup declined",
            "recycled" => "Recycled · device report",
            "paused" => "Gitea access denied",
            _ => "Blocked",
        };
        let mut tools = String::new();
        if admin {
            if matches!(state.as_str(), "active" | "paused") {
                tools += &form(&a, "pause", &id, "Block copy")
            }
            if !matches!(state.as_str(), "requested" | "recycled") {
                tools+=&format!("<details><summary>Request cleanup</summary>Block this copy and ask the artist to move it to the Recycle Bin.{}",form(&a,"cleanup",&id,"Confirm request"));
            }
        }
        write!(body,"<tr><th scope=row>{}</th><td>#{} · {}<br><small>{}</small></td><td>{status}</td><td>{}</td><td>{}</td><td>{tools}</td></tr>",esc(&r.get::<_,String>(1)?),id,esc(&r.get::<_,String>(2)?),esc(&r.get::<_,String>(3)?),stamp(r.get(5)?),if changes<0{"Unknown".into()}else{changes.to_string()}).unwrap()
    }
    if count == 0 {
        body.push_str("<tr><td colspan=6>No devices connected yet.</td></tr>")
    }
    body.push_str("</tbody></table></div><p>Counts exclude ignored files and local commits. Check unpublished work and reservations with the artist before offboarding. Status reflects the last check-in.</p>");
    if admin {
        write!(body,"<section><h2>Offline access</h2><p>New limits apply at the next successful check-in.</p><form method=post action=/action><input type=hidden name=csrf value='{}'><input type=hidden name=action value=policy><label>Allow offline work for<select name=target>",a.csrf).unwrap();
        for (n, label) in [
            (300, "5 minutes"),
            (14400, "4 hours"),
            (86400, "1 day"),
            (604800, "7 days"),
        ] {
            write!(
                body,
                "<option value='{n}' {}>{label}</option>",
                if ttl == n { "selected" } else { "" }
            )
            .unwrap()
        }
        write!(body,"</select></label><button>Save policy</button></form></section><h2>People</h2><p>Offboarding blocks Studio sign-in and requests cleanup on all enrolled copies. <a href='{}'>Remove access in Gitea</a> separately. Re-enabling sign-in requires new enrollment.</p>",s.git).unwrap();
        let mut q = d.prepare("SELECT uid,name,blocked FROM users ORDER BY name")?;
        let mut rows = q.query([])?;
        while let Some(r) = rows.next()? {
            let uid: i64 = r.get(0)?;
            let name = esc(&r.get::<_, String>(1)?);
            let action = if s.admins.contains(&uid) {
                "Administrator".into()
            } else if r.get(2)? {
                form(&a, "restore", &uid.to_string(), "Allow sign-in")
            } else {
                format!("<details><summary>Offboard</summary>Block {name} and request cleanup for every enrolled copy?{}</details>",form(&a,"offboard",&uid.to_string(),"Confirm offboarding"))
            };
            write!(
                body,
                "<header><strong>{name} · #{uid}</strong>{action}</header>"
            )
            .unwrap();
        }
        body.push_str("<h2>Audit log</h2><p>Latest 200 events · UTC</p><div class=scroll tabindex=0 role=region aria-label='Audit log'><table><thead><tr><th scope=col>Time</th><th scope=col>Gitea ID</th><th scope=col>Event</th><th scope=col>Details</th></tr></thead><tbody>");
        let mut q = d.prepare("SELECT * FROM events ORDER BY rowid DESC LIMIT 200")?;
        let mut rows = q.query([])?;
        while let Some(r) = rows.next()? {
            write!(
                body,
                "<tr><td>{}</td><td>#{}</td><td>{}</td><td>{}</td></tr>",
                stamp(r.get(0)?),
                r.get::<_, i64>(1)?,
                esc(&r.get::<_, String>(2)?),
                esc(&r.get::<_, String>(3)?)
            )
            .unwrap()
        }
        body.push_str("</tbody></table></div>");
    }
    Ok(page(body))
}
