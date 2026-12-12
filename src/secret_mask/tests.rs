use super::*;

// Samples are assembled at run time so the source holds no literal in a credential format.
fn hex(length: usize) -> String {
    "0123456789abcdef".repeat(8).chars().take(length).collect()
}
fn mixed(length: usize) -> String {
    "a1B2c3D4e5F6g7H8i9J0"
        .repeat(8)
        .chars()
        .take(length)
        .collect()
}
fn stars(length: usize) -> String {
    MASK.to_string().repeat(length)
}
fn masked_prefixed(value: &str) -> String {
    let keep: String = value.chars().take(VISIBLE_PREFIX).collect();
    format!("{keep}{}", stars(value.chars().count() - VISIBLE_PREFIX))
}
fn dashes() -> String {
    "-".repeat(5)
}
fn begin_line(label: &str) -> String {
    if label.is_empty() {
        format!("{}BEGIN PRIVATE KEY{}", dashes(), dashes())
    } else {
        format!("{}BEGIN {label} PRIVATE KEY{}", dashes(), dashes())
    }
}
fn end_line(label: &str) -> String {
    if label.is_empty() {
        format!("{}END PRIVATE KEY{}", dashes(), dashes())
    } else {
        format!("{}END {label} PRIVATE KEY{}", dashes(), dashes())
    }
}

#[test]
fn recognizes_each_format_inside_a_sentence() {
    let samples: Vec<(&str, String)> = vec![
        ("model-service key", format!("sk-{}", hex(32))),
        (
            "project-scoped model-service key",
            format!("sk-proj-{}", mixed(48)),
        ),
        ("Google API key", format!("AIza{}", mixed(35))),
        ("GitHub classic token", format!("ghp_{}", mixed(36))),
        ("GitHub oauth token", format!("gho_{}", mixed(36))),
        ("GitHub user-to-server token", format!("ghu_{}", mixed(36))),
        (
            "GitHub server-to-server token",
            format!("ghs_{}", mixed(36)),
        ),
        ("GitHub refresh token", format!("ghr_{}", mixed(36))),
        (
            "GitHub fine-grained token",
            format!("github_pat_{}_{}", mixed(22), mixed(59)),
        ),
        ("GitLab token", format!("glpat-{}", mixed(20))),
        ("npm token", format!("npm_{}", mixed(36))),
        ("Hugging Face token", format!("hf_{}", mixed(34))),
        ("AWS access key ID", format!("AKIA{}", "ABCDEFGHIJ234567")),
        (
            "temporary AWS access key ID",
            format!("ASIA{}", "ABCDEFGHIJ234567"),
        ),
        ("Alibaba Cloud AccessKey ID", format!("LTAI{}", mixed(20))),
        ("Tencent Cloud SecretId", format!("AKID{}", mixed(32))),
        ("Slack token", format!("xoxb-1234567890-{}", mixed(24))),
        ("Slack app token", format!("xoxa-{}", mixed(24))),
        ("Stripe secret key", format!("sk_live_{}", mixed(24))),
        ("Stripe test secret key", format!("sk_test_{}", mixed(24))),
        ("Stripe restricted key", format!("rk_test_{}", mixed(24))),
        ("Stripe webhook secret", format!("whsec_{}", mixed(32))),
        (
            "JSON Web Token",
            format!("eyJ{}.eyJ{}.{}", mixed(17), mixed(30), mixed(43)),
        ),
    ];
    for (name, sample) in &samples {
        let text = format!("用 {sample} 试试");
        assert_eq!(
            mask_secrets(&text),
            format!("用 {} 试试", masked_prefixed(sample)),
            "{name}"
        );
    }
}

#[test]
fn leaves_text_without_credentials_unchanged() {
    let cases: Vec<String> = vec![
        String::new(),
        "   \n\n  ".to_string(),
        "把密码改一下，token 用量也看看，password=hunter2".to_string(),
        "sk-button-primary-large-rounded".to_string(),
        "sk-12345".to_string(),
        format!("task-{}", hex(32)),
        hex(40),
        "123e4567-e89b-12d3-a456-426614174000".to_string(),
        "https://example.com:8080/a@b https://user@example.com/x git@github.com:o/r.git".to_string(),
        "https://example.com:8443?email=alice@example.org https://example.com:8443#alice@example.org".to_string(),
        format!("HTTPS://user:{}@host", "p4ss".to_string()),
        format!("a://u:{}@h", "p4ss".to_string()),
        format!("postgres://{}:{}@db", "u".repeat(257), "p4ss"),
        format!("postgres://u:{}@db", "p?ss"),
        // Seventeen upper-alnum characters after AKIA: over the bounded length.
        format!("AKIA{} ", "ABCDEFGHIJ2345678"),
        // Sixteen, but a word character follows, so there is no boundary.
        format!("AKIA{}a", "ABCDEFGHIJ234567"),
        format!("AKID{} ", mixed(40)),
    ];
    for text in &cases {
        assert_eq!(mask_secrets(text), *text, "{text:?}");
    }
}

#[test]
fn masks_a_key_and_keeps_eight_characters() {
    let key = format!("sk-{}", hex(32));
    assert_eq!(
        mask_secrets(&format!("{key}用这个")),
        format!("{}用这个", masked_prefixed(&key))
    );
    // The e2e golden shape: a seeded user message carrying one credential.
    let prompt = format!("{key} is the key for this task.");
    assert_eq!(
        mask_secrets(&prompt),
        format!("{} is the key for this task.", masked_prefixed(&key))
    );
}

#[test]
fn masks_only_the_password_of_an_address() {
    let password = "p4ss-W0rd";
    let text = format!("postgres://admin:{password}@db.internal:5432/app");
    assert_eq!(
        mask_secrets(&text),
        format!("postgres://admin:{}@db.internal:5432/app", stars(9))
    );
    // No user name at all.
    let text = format!("redis://:{password}@cache:6379/0");
    assert_eq!(
        mask_secrets(&text),
        format!("redis://:{}@cache:6379/0", stars(9))
    );
    // A token used as the password is masked completely, not to eight characters.
    let token = format!("ghp_{}", mixed(36));
    let text = format!("git clone https://x-access-token:{token}@github.com/o/r.git");
    assert_eq!(
        mask_secrets(&text),
        format!(
            "git clone https://x-access-token:{}@github.com/o/r.git",
            stars(token.chars().count())
        )
    );
    // One mark per code point: an astral character is one mark.
    let text = format!("postgres://u:p{}x@db", "🙂");
    assert_eq!(mask_secrets(&text), format!("postgres://u:{}@db", stars(3)));
    // A 256-character user name is still an address; 257 is not (covered above).
    let text = format!("postgres://{}:p4ss@db", "u".repeat(256));
    assert_eq!(
        mask_secrets(&text),
        format!("postgres://{}:{}@db", "u".repeat(256), stars(4))
    );
}

#[test]
fn masks_a_key_in_an_address_user_name_and_the_password_separately() {
    let key = format!("sk-{}", hex(32));
    let token = format!("ghp_{}", mixed(36));
    let text = format!("https://{key}:p4ss-W0rd@api.example.com {token}");
    let expected = format!(
        "https://{}:{}@api.example.com {}",
        masked_prefixed(&key),
        stars(9),
        masked_prefixed(&token)
    );
    assert_eq!(mask_secrets(&text), expected);
}

#[test]
fn joins_overlapping_matches_under_the_earliest_mask() {
    let slack = "xoxb-1234567890-".to_string();
    let key = format!("sk-abc_{}", mixed(20));
    let merged = format!("{slack}{key}");
    assert_eq!(
        mask_secrets(&format!("{merged} 完")),
        format!("{} 完", masked_prefixed(&merged))
    );
    // LTAI bounded run swallows the following AIza text at a word boundary.
    let text = format!("LTAI{} ", "zaa1B2c3D4e5F6");
    assert_eq!(
        mask_secrets(&text),
        format!("{} ", masked_prefixed("LTAIzaa1B2c3D4e5F6"))
    );
}

#[test]
fn google_key_matches_exactly_35_characters() {
    let sample = format!("AIza{}", mixed(36));
    let head: String = sample.chars().take(39).collect();
    let tail: String = sample.chars().skip(39).collect();
    assert_eq!(
        mask_secrets(&sample),
        format!("{}{tail}", masked_prefixed(&head))
    );
}

#[test]
fn masks_private_key_bodies_and_keeps_header_and_footer_lines() {
    let begin = begin_line("OPENSSH");
    let end = end_line("OPENSSH");
    let block = [
        begin.clone(),
        "b3BlbnNzaC1rZXk".into(),
        "AAAAB3NzaC1yc2E=".into(),
        end.clone(),
    ]
    .join("\n");
    let text = format!("私钥在这\n{block}\n帮我配一下");
    let expected_masked = [begin.clone(), stars(15), stars(16), end.clone()].join("\n");
    assert_eq!(
        mask_secrets(&text),
        format!("私钥在这\n{expected_masked}\n帮我配一下")
    );

    // CRLF line endings keep their carriage returns.
    let begin = begin_line("");
    let end = end_line("");
    let text = [begin.clone(), "MIIEvQIBADANBgkq".into(), end.clone()].join("\r\n");
    assert_eq!(
        mask_secrets(&text),
        [begin.clone(), stars(16), end.clone()].join("\r\n")
    );

    // A block cut off before its END line masks to the end of the text.
    let begin = begin_line("RSA");
    let text = format!("{begin}\nMIIEowIBAAKCAQEA");
    assert_eq!(mask_secrets(&text), format!("{begin}\n{}", stars(16)));

    // Body lines count one mark per code point.
    let body: String = ["a", "🙂", "b", "🙂", "c", "🙂", "x", "🙂"].concat();
    let text = [begin_line(""), body, end_line("")].join("\n");
    assert_eq!(
        mask_secrets(&text),
        [begin_line(""), stars(8), end_line("")].join("\n")
    );
}

#[test]
fn masks_one_line_and_long_private_key_blocks() {
    let begin = begin_line("");
    let end = end_line("");
    let block = format!("{begin}abcd{end}");
    let masked_block = stars(block.chars().count());
    assert_eq!(mask_secrets(&block), masked_block);
    assert_eq!(
        mask_secrets(&format!("{block} {block} 完")),
        format!("{masked_block} {masked_block} 完")
    );
    // Body lines longer than four thousand characters, before either line break.
    let text = format!(
        "{begin}\n{}\r\n{}\nC\n{end}",
        "A".repeat(5_000),
        "B".repeat(5_000)
    );
    let expected = format!(
        "{begin}\n{}\r\n{}\n{}\n{end}",
        stars(5_000),
        stars(5_000),
        stars(1)
    );
    assert_eq!(mask_secrets(&text), expected);
}

#[test]
fn finds_a_private_key_block_after_a_key_prefix_stub() {
    let begin = begin_line("RSA");
    let end = end_line("RSA");
    let block = [begin.clone(), "MIIEowIBAAKCAQEA".into(), end.clone()].join("\n");
    let masked_block = [begin, stars(16), end].join("\n");
    for prefix in ["sk-", "glpat-", "xoxb-"] {
        let stub = &prefix[..prefix.len() - 1];
        assert_eq!(
            mask_secrets(&format!("x{stub}{block}")),
            format!("x{stub}{masked_block}"),
            "{prefix}"
        );
    }
}

#[test]
fn joins_a_private_key_block_inside_a_key_and_hides_addresses_in_blocks() {
    let key = format!("sk-{}", hex(20));
    let block = [begin_line("RSA"), "MIIE".into(), end_line("RSA")].join("\r\n");
    let text = format!("{key}{block}");
    let tail: String = text
        .chars()
        .skip(8)
        .collect::<String>()
        .split("\r\n")
        .map(|line| stars(line.chars().count()))
        .collect::<Vec<_>>()
        .join("\r\n");
    let head: String = text.chars().take(8).collect();
    assert_eq!(mask_secrets(&text), format!("{head}{tail}"));

    // An address inside a block is masked as part of the block.
    let inner_key = format!("sk-{}", hex(32));
    let block = [
        begin_line(""),
        "https://u:p4ss@host".into(),
        inner_key.clone(),
        end_line(""),
    ]
    .join("\n");
    let expected = [
        begin_line(""),
        stars(19),
        stars(inner_key.chars().count()),
        end_line(""),
    ]
    .join("\n");
    assert_eq!(
        mask_secrets(&format!("{block}\n用这个")),
        format!("{expected}\n用这个")
    );
}

#[test]
fn masks_a_key_longer_than_four_thousand_characters() {
    let key = format!("sk-{}{}", hex(16), "a".repeat(5_000));
    assert_eq!(
        mask_secrets(&format!("{key} 完")),
        format!("{} 完", masked_prefixed(&key))
    );
}

fn raw_join(text: &str) -> String {
    mask_segments(text)
        .into_iter()
        .map(|segment| match segment {
            MaskSegment::Plain(text) => text,
            MaskSegment::Secret { raw, .. } => raw,
        })
        .collect()
}

#[test]
fn segments_split_each_credential_kind_and_rebuild_the_input() {
    let key = format!("sk-{}", hex(32));
    let token = format!("ghp_{}", mixed(36));
    let block = [begin_line("RSA"), "MIIE".into(), end_line("RSA")].join("\n");
    let cases: Vec<(String, Vec<MaskSegment>)> = vec![
        ("plain only".into(), vec![MaskSegment::Plain("plain only".into())]),
        (String::new(), vec![MaskSegment::Plain(String::new())]),
        (
            format!("use {key} now"),
            vec![
                MaskSegment::Plain("use ".into()),
                MaskSegment::Secret {
                    masked: masked_prefixed(&key),
                    raw: key.clone(),
                },
                MaskSegment::Plain(" now".into()),
            ],
        ),
        (
            "postgres://admin:p4ss-W0rd@db/app".into(),
            vec![
                MaskSegment::Plain("postgres://admin:".into()),
                MaskSegment::Secret {
                    masked: stars(9),
                    raw: "p4ss-W0rd".into(),
                },
                MaskSegment::Plain("@db/app".into()),
            ],
        ),
        (
            format!("{block}\n用这个"),
            vec![
                MaskSegment::Secret {
                    masked: [begin_line("RSA"), stars(4), end_line("RSA")].join("\n"),
                    raw: block.clone(),
                },
                MaskSegment::Plain("\n用这个".into()),
            ],
        ),
        (
            format!("{key} {token}"),
            vec![
                MaskSegment::Secret {
                    masked: masked_prefixed(&key),
                    raw: key.clone(),
                },
                MaskSegment::Plain(" ".into()),
                MaskSegment::Secret {
                    masked: masked_prefixed(&token),
                    raw: token.clone(),
                },
            ],
        ),
        // Overlapping candidates join into one secret segment.
        (
            format!("xoxb-1234567890-sk-abc_{}", mixed(20)),
            vec![MaskSegment::Secret {
                masked: masked_prefixed(&format!("xoxb-1234567890-sk-abc_{}", mixed(20))),
                raw: format!("xoxb-1234567890-sk-abc_{}", mixed(20)),
            }],
        ),
    ];
    for (text, expected) in &cases {
        assert_eq!(&mask_segments(text), expected, "{text:?}");
        assert_eq!(raw_join(text), *text, "{text:?}");
    }
}

#[test]
fn segments_match_the_masked_string() {
    for text in [
        format!("sk-{} 是密钥", hex(32)),
        format!(
            "postgres://{}:p4ss@db ghp_{}",
            "u".repeat(256),
            mixed(36)
        ),
        [begin_line(""), "MIIEowIBAAKCAQEA".into()].join("\n"),
        "no credentials at all".to_string(),
    ] {
        let shown: String = mask_segments(&text)
            .into_iter()
            .map(|segment| match segment {
                MaskSegment::Plain(text) => text,
                MaskSegment::Secret { masked, .. } => masked,
            })
            .collect();
        assert_eq!(shown, mask_secrets(&text), "{text:?}");
        assert_eq!(raw_join(&text), text, "{text:?}");
    }
}
