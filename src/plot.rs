use crate::{model::*, ui::esc};
use std::fmt::Write;
pub fn plot(e: &Entry, other: Option<&Entry>, private: bool) -> String {
    let rows = e.readings().unwrap_or_default();
    let reference = other.and_then(|x| x.readings().ok()).unwrap_or_default();
    let end = e.n("drop").max(other.map_or(0, |x| x.n("drop")));
    let x = |t: u32| 60. + t as f64 * 700. / end as f64;
    let mut html = String::from("<h2>Bean Telemetry</h2>");
    let temps: Vec<_> = rows
        .iter()
        .chain(&reference)
        .filter_map(|r| r.temp)
        .collect();
    if temps.is_empty() {
        html.push_str("<p>No temperature measurements recorded.</p>")
    } else {
        let low = temps.iter().copied().fold(f64::INFINITY, f64::min).floor() - 5.;
        let high = temps
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max)
            .ceil()
            + 5.;
        let y = |v: f64| 260. - 195. * (v - low) / (high - low);
        html.push_str(r#"<div class="plot"><svg viewBox="0 0 810 310" aria-label="Measured temperatures in degrees Celsius over elapsed time"><g class="axes">"#);
        for i in 0..=5 {
            let v = low + (high - low) * i as f64 / 5.;
            let t = end * i / 5;
            write!(html,r#"<path d="M60 {0}H760 M{1} 65V260"/><text x="6" y="{0}">{v:.0}°</text><text x="{1}" y="291" text-anchor="middle">{2}</text>"#,y(v),x(t),clock(t)).unwrap();
        }
        html.push_str("</g>");
        for (k, label, i) in [
            ("yellow", "Y", 0),
            ("first", "1C", 1),
            ("second", "2C", 0),
            ("drop", "D", 1),
        ] {
            let t = e.n(k);
            if t > 0 {
                write!(html,r#"<path class="event" d="M{0} 55V260"/><text x="{0}" y="{1}" text-anchor="middle">{label}</text>"#,x(t),25+i*22).unwrap();
            }
        }
        for (data, class) in [(&reference, "ref"), (&rows, "run")] {
            let mut points = String::new();
            let mut dots = String::new();
            for r in data {
                if let Some(t) = r.temp {
                    write!(points, "{},{} ", x(r.sec), y(t)).unwrap();
                    write!(dots,r#"<circle tabindex="0" cx="{}" cy="{}" r="5"><title>{} · {} °C</title></circle>"#,x(r.sec),y(t),clock(r.sec),t).unwrap();
                }
            }
            write!(
                html,
                r#"<g class="{class}"><polyline points="{points}"/>{dots}</g>"#
            )
            .unwrap();
        }
        html.push_str("</svg></div><output>Focus a measured point for time and °C. Lines connect samples only.</output>");
        if let Some(o) = other {
            write!(
                html,
                "<p>Orange · HB-{:04} / dashed · HB-{:04} (reference)</p>",
                e.id, o.id
            )
            .unwrap();
        }
    }
    html.push_str("<dl>");
    for (key, label) in [
        ("yellow", "Yellowing (Y)"),
        ("first", "First crack (1C)"),
        ("second", "Second crack (2C)"),
        ("drop", "Drop (D)"),
    ] {
        let t = e.n(key);
        write!(
            html,
            "<div><dt>{label}</dt><dd>{}</dd></div>",
            if t > 0 { clock(t) } else { "—".into() }
        )
        .unwrap();
    }
    let (yellow, first, drop) = (e.n("yellow"), e.n("first"), e.n("drop"));
    if yellow > 0 {
        write!(html, "<div><dt>Drying</dt><dd>{}</dd></div>", clock(yellow)).unwrap();
    }
    if first > 0 {
        if yellow > 0 {
            write!(
                html,
                "<div><dt>Yellow to crack</dt><dd>{}</dd></div>",
                clock(first - yellow)
            )
            .unwrap();
        }
        write!(
            html,
            "<div><dt>Development</dt><dd>{} · {:.1}%</dd></div>",
            clock(drop - first),
            100. * (drop - first) as f64 / drop as f64
        )
        .unwrap();
    }
    html.push_str("</dl>");
    if !rows.is_empty() {
        html.push_str("<details><summary>Observation log · interval RoR</summary><p>Rate of rise is the average °C per minute between successive measured points. A dash means unavailable.</p><table><tr><th>Time</th><th>°C</th><th>°C/min</th>");
        if private {
            html.push_str("<th>Adjustment</th>");
        }
        html.push_str("</tr>");
        let mut prev: Option<(u32, f64)> = None;
        for r in rows {
            if !private && r.temp.is_none() {
                continue;
            }
            let mut rate = "—".into();
            if let Some(t) = r.temp {
                if let Some((s, v)) = prev {
                    rate = format!("{:.1}", 60. * (t - v) / (r.sec - s) as f64);
                }
                prev = Some((r.sec, t));
            }
            write!(
                html,
                "<tr><td>{}</td><td>{}</td><td>{rate}</td>",
                clock(r.sec),
                r.temp.map_or("—".into(), |v| v.to_string())
            )
            .unwrap();
            if private {
                write!(html, "<td>{}</td>", esc(&r.setting)).unwrap();
            }
            html.push_str("</tr>");
        }
        html.push_str("</table></details>");
    }
    html
}
