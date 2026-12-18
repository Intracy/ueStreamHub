use super::*;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::{connect_async, tungstenite::Message};

fn append(h: &Hub, platform: &str, user: &str, text: &str) {
    let mut lines = h.chat.lock().unwrap();
    if lines.len() >= 80 {
        lines.pop_front();
    }
    lines.push_back(json!({"platform":platform,"user":user.chars().take(60).collect::<String>(),"text":text.chars().take(500).collect::<String>()}));
}
fn irc(line: &str) -> Option<(&str, &str)> {
    let (src, rest) = line.split_once(" PRIVMSG #")?;
    let nick = src.strip_prefix(':')?.split_once('!')?.0;
    Some((nick, rest.split_once(" :")?.1))
}
async fn twitch(h: &Hub, nick: &str, channel: &str, token: &str) -> Option<()> {
    let (mut ws, _) = connect_async("wss://irc-ws.chat.twitch.tv:443")
        .await
        .ok()?;
    for cmd in [
        format!("PASS oauth:{token}"),
        format!("NICK {nick}"),
        format!("JOIN #{channel}"),
    ] {
        ws.send(Message::text(format!("{cmd}\r\n"))).await.ok()?;
    }
    while let Some(msg) = ws.next().await {
        if let Message::Text(payload) = msg.ok()? {
            for line in payload.lines() {
                if let Some(s) = line.strip_prefix("PING ") {
                    ws.send(Message::text(format!("PONG {s}\r\n"))).await.ok()?;
                } else if let Some((u, t)) = irc(line) {
                    append(h, "Twitch", u, t);
                } else if line.contains(" 001 ") {
                    h.stat("twitch_chat", json!("Verbunden"));
                } else if line.contains(" NOTICE ") {
                    return None;
                }
            }
        }
    }
    None
}
async fn youtube(h: Hub, id: String, token: String) {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap();
    let mut page = String::new();
    loop {
        let mut req = client
            .get("https://www.googleapis.com/youtube/v3/liveChat/messages")
            .query(&[
                ("part", "id,snippet,authorDetails"),
                ("liveChatId", id.as_str()),
            ])
            .bearer_auth(&token);
        if !page.is_empty() {
            req = req.query(&[("pageToken", &page)]);
        }
        let result = async {
            req.send()
                .await
                .ok()?
                .error_for_status()
                .ok()?
                .json::<Value>()
                .await
                .ok()
        }
        .await;
        let mut ms = 60000;
        if let Some(data) = result {
            h.stat("youtube_chat", json!("Verbunden"));
            if let Some(items) = data["items"].as_array() {
                for item in items {
                    if let (Some(user), Some(text)) = (
                        item["authorDetails"]["displayName"].as_str(),
                        item["snippet"]["displayMessage"].as_str(),
                    ) {
                        append(&h, "YouTube", user, text);
                    }
                }
            }
            let Some(next) = data["nextPageToken"].as_str() else {
                break;
            };
            page = next.into();
            ms = data["pollingIntervalMillis"]
                .as_u64()
                .unwrap_or(10000)
                .max(5000);
        } else {
            h.stat("youtube_chat", json!("API-Fehler"));
        }
        tokio::time::sleep(Duration::from_millis(ms)).await;
    }
    h.stat("youtube_chat", json!("Beendet"));
}
pub fn start(h: Hub) {
    if let (Ok(id), Ok(token)) = (env::var("YT_CHAT_ID"), env::var("YT_CHAT_TOKEN")) {
        tokio::spawn(youtube(h.clone(), id, token));
    }
    if let (Ok(nick), Ok(channel), Ok(token)) = (
        env::var("TWITCH_NICK"),
        env::var("TWITCH_CHANNEL"),
        env::var("TWITCH_CHAT_TOKEN"),
    ) {
        assert!(
            [&nick, &channel, &token]
                .iter()
                .all(|v| !v.contains(['\n', '\r']))
        );
        tokio::spawn(async move {
            loop {
                twitch(&h, &nick, &channel, &token).await;
                h.stat("twitch_chat", json!("Getrennt"));
                tokio::time::sleep(Duration::from_secs(30)).await;
            }
        });
    }
}
#[test]
fn parse() {
    assert_eq!(
        irc(":kim!kim@test PRIVMSG #irl :hi :all"),
        Some(("kim", "hi :all"))
    );
    assert!(irc("PING :test").is_none());
}
