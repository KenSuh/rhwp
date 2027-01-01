//! 관계형 검사 — GearUp 포크 회귀 계약을 v0.9.3 공개 API 로 옮겼다.
//! 주석 갱신: 2026-12-30 21:11 KST. 원본 = GearUp 포크 `10e5ce8066` 의 `tests/hwpx_field_cross_paragraph.rs`.
//!
//! Visual Sweep 측정 안 함 — 독립 한컴 Print PDF 와의 일치율 근거로 쓰지 않는다.
//!
//! 문단을 건너 끝나는 HWPX 필드의 열기·저장→재열기 왕복과 짝 없는 fieldEnd 거부를 검증한다.
//!
//! 필드 짝은 같은 문단 목록(본문·셀·글상자) 범위의 스택으로 판정한다. T5 는 한컴이 만든 결재 양식으로
//! `fieldBegin`(누름틀 «본문») 이 앞 문단에, `fieldEnd` 가 구역 마지막 문단에 있다.

use quick_xml::events::Event;
use quick_xml::Reader;
use rhwp::model::control::Control;
use rhwp::parser::hwpx::parse_hwpx;
use rhwp::serializer::hwpx::serialize_hwpx;

const T5: &[u8] = include_bytes!("../fixtures/table-fidelity/T5_36395325_gyeoljae_consulting.hwpx");

fn fixture(body: &str) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    let template = include_bytes!("../../samples/hwpx/ref/ref_empty.hwpx");
    let mut original = zip::ZipArchive::new(Cursor::new(template)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let section = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><hs:sec xmlns:hp="http://www.hancom.co.kr/hwpml/2011/paragraph" xmlns:hs="http://www.hancom.co.kr/hwpml/2011/section" xmlns:hc="http://www.hancom.co.kr/hwpml/2011/core">{body}</hs:sec>"#
    );
    for i in 0..original.len() {
        let mut entry = original.by_index(i).unwrap();
        let name = entry.name().unwrap().to_string();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Contents/section0.xml" {
            bytes = section.as_bytes().to_vec();
        }
        output
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn section_xml(hwpx: &[u8]) -> String {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(hwpx)).unwrap();
    let mut xml = String::new();
    archive
        .by_name("Contents/section0.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

/// 필드 경계와 문단 경계·글자를 문서 순서로 모은다.
/// `P(` / `)P` 는 문단 열림·닫힘, `B{id}` / `E{id}` 는 필드 시작·끝, 그 밖은 글자다.
/// 각 경계는 원문 속성 전부(`B`/`E` 뒤 괄호)를 함께 적어 속성 보존도 같이 본다.
fn field_tokens(xml: &str) -> Vec<String> {
    let mut reader = Reader::from_str(xml);
    let mut out = Vec::new();
    let mut in_text = 0usize;
    let mut buf = Vec::new();
    let attrs = |e: &quick_xml::events::BytesStart| {
        let mut v: Vec<String> = e
            .attributes()
            .flatten()
            .map(|a| format!("{}={}", a.key.as_ref(), a.value))
            .collect();
        v.sort();
        v.join(",")
    };
    loop {
        match reader.read_event_into(&mut buf).unwrap() {
            Event::Start(e) => match e.local_name().as_ref() {
                "p" => out.push("P(".into()),
                "t" => in_text += 1,
                "fieldBegin" => out.push(format!("B[{}]", attrs(&e))),
                _ => {}
            },
            Event::Empty(e) => match e.local_name().as_ref() {
                "fieldBegin" => out.push(format!("B[{}]", attrs(&e))),
                "fieldEnd" => out.push(format!("E[{}]", attrs(&e))),
                _ => {}
            },
            Event::End(e) => match e.local_name().as_ref() {
                "p" => out.push(")P".into()),
                "t" => in_text -= 1,
                _ => {}
            },
            ev @ (Event::Text(_) | Event::GeneralRef(_)) if in_text > 0 => {
                // quick-xml 은 `&apos;` 같은 엔티티 참조를 Text 와 따로(GeneralRef) 준다 — 글자로 풀어 잇는다.
                let s = match ev {
                    Event::Text(t) => t.as_ref().to_string(),
                    Event::GeneralRef(r) => match r.as_ref() {
                        "apos" => "'".into(),
                        "quot" => "\"".into(),
                        "amp" => "&".into(),
                        "lt" => "<".into(),
                        "gt" => ">".into(),
                        other => format!("&{other};"),
                    },
                    _ => unreachable!(),
                };
                if !s.is_empty() {
                    match out.last_mut() {
                        Some(last) if last.starts_with('"') => {
                            last.pop();
                            last.push_str(&s);
                            last.push('"');
                        }
                        _ => out.push(format!("\"{s}\"")),
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

/// 필드 경계·문단 경계만 남긴다(글자 제외).
fn boundaries(tokens: &[String]) -> Vec<String> {
    tokens
        .iter()
        .filter(|t| !t.starts_with('"'))
        .cloned()
        .collect()
}

/// `B...` 부터 짝 `E...` 까지 사이의 글자를 이어 붙인다(필드 내용).
/// 공백 문자는 뺀다 — 특수 공백 요소(`hp:fwSpace` 등)가 저장 뒤 같은 공백 글자로 바뀌는 것은 필드와 무관한
/// 기존 표현 정규화이고, v374 조건 1 판정도 공백 표현 차이를 내용 손실로 세지 않는다.
fn field_content(tokens: &[String]) -> String {
    let start = tokens.iter().position(|t| t.starts_with('B')).unwrap();
    let end = tokens.iter().position(|t| t.starts_with('E')).unwrap();
    tokens[start..end]
        .iter()
        .filter(|t| t.starts_with('"'))
        .flat_map(|t| t.trim_matches('"').chars())
        .filter(|c| !c.is_whitespace())
        .collect()
}

fn field_count(doc: &rhwp::model::document::Document) -> usize {
    doc.sections
        .iter()
        .flat_map(|s| s.paragraphs.iter())
        .flat_map(|p| p.controls.iter())
        .filter(|c| matches!(c, Control::Field(_)))
        .count()
}

#[test]
fn t5_opens_through_parser_and_document_core() {
    let doc = parse_hwpx(T5).expect("T5 must open: its fieldBegin/fieldEnd pair spans paragraphs");
    assert_eq!(field_count(&doc), 1);
    rhwp::DocumentCore::from_bytes(T5).expect("T5 must open through DocumentCore");
}

/// 원본 T5 그대로 저장→재열기→재저장한다(두 번째 그림은 `binaryItemIDRef=""` 그림 없는 그림 개체).
#[test]
fn t5_cross_paragraph_field_round_trips() {
    let doc = parse_hwpx(T5).expect("T5 open");
    let original = field_tokens(&section_xml(T5));
    let saved = serialize_hwpx(&doc).expect("T5 save");
    let reopened = parse_hwpx(&saved).expect("T5 reopen");
    assert_eq!(field_count(&reopened), 1);
    let saved_tokens = field_tokens(&section_xml(&saved));

    // 필드 경계는 한 쌍이고, 같은 문단 위치·같은 속성으로 남는다.
    let begins = |t: &[String]| t.iter().filter(|x| x.starts_with('B')).count();
    let ends = |t: &[String]| t.iter().filter(|x| x.starts_with('E')).count();
    assert_eq!((begins(&original), ends(&original)), (1, 1));
    assert_eq!((begins(&saved_tokens), ends(&saved_tokens)), (1, 1));
    assert_eq!(boundaries(&saved_tokens), boundaries(&original));
    // 필드 내용(시작과 끝 사이 글자)이 같다.
    assert_eq!(field_content(&saved_tokens), field_content(&original));

    // 두 번째 저장도 같은 바이트의 section XML 을 낸다.
    let saved2 = serialize_hwpx(&reopened).expect("T5 second save");
    assert_eq!(section_xml(&saved2), section_xml(&saved));
}

const P: &str = r#"<hp:p paraPrIDRef="0" styleIDRef="0">"#;

fn begin(id: u32) -> String {
    format!(
        r#"<hp:ctrl><hp:fieldBegin id="{id}" type="CLICK_HERE" name="본문{id}" editable="1" dirty="0" zorder="-1" fieldid="{}"><hp:parameters cnt="1" name=""><hp:stringParam name="Command">안내;</hp:stringParam></hp:parameters></hp:fieldBegin></hp:ctrl>"#,
        id + 500
    )
}

fn end(id: u32) -> String {
    format!(
        r#"<hp:ctrl><hp:fieldEnd beginIDRef="{id}" fieldid="{}"/></hp:ctrl>"#,
        id + 500
    )
}

/// 본문 세 문단에 걸친 필드 하나 + 같은 문단 안 필드 하나.
fn body_spanning_fixture() -> String {
    format!(
        r#"{P}<hp:run charPrIDRef="0"><hp:t>앞😀</hp:t>{b1}<hp:t>시작</hp:t></hp:run></hp:p>{P}<hp:run charPrIDRef="0"><hp:t>가운데</hp:t>{b2}<hp:t>안</hp:t>{e2}</hp:run></hp:p>{P}<hp:run charPrIDRef="0"><hp:t>끝</hp:t>{e1}<hp:t>뒤</hp:t></hp:run></hp:p>"#,
        b1 = begin(1),
        b2 = begin(2),
        e1 = end(1),
        e2 = end(2),
    )
}

#[test]
fn body_field_spanning_paragraphs_round_trips_two_saves() {
    let input = fixture(&body_spanning_fixture());
    let doc = parse_hwpx(&input).expect("field ending in a later body paragraph must open");
    let original = field_tokens(&section_xml(&input));

    // 시작 문단은 이 필드의 field_ranges 를 갖지 않는다(같은 문단 안 필드만 범위를 갖는다).
    let paras = &doc.sections[0].paragraphs;
    assert!(paras[0].field_ranges.as_slice().is_empty());
    assert_eq!(paras[1].field_ranges.as_slice().len(), 1);
    assert_eq!(paras[0].text.as_str(), "앞😀시작");
    assert_eq!(paras[2].text.as_str(), "끝뒤");

    let saved = serialize_hwpx(&doc).expect("save");
    let saved_tokens = field_tokens(&section_xml(&saved));
    assert_eq!(saved_tokens, original);
    let reopened = parse_hwpx(&saved).expect("reopen");
    let saved2 = serialize_hwpx(&reopened).expect("second save");
    assert_eq!(section_xml(&saved2), section_xml(&saved));
}

#[test]
fn cell_field_spanning_paragraphs_round_trips() {
    let cell = format!(
        r#"<hp:tbl id="7" rowCnt="1" colCnt="1" cellSpacing="0" borderFillIDRef="1"><hp:sz width="1000" widthRelTo="ABSOLUTE" height="1000" heightRelTo="ABSOLUTE" protect="0"/><hp:pos treatAsChar="1" affectLSpacing="0" flowWithText="1" allowOverlap="0" holdAnchorAndSO="0" vertRelTo="PARA" horzRelTo="PARA" vertAlign="TOP" horzAlign="LEFT" vertOffset="0" horzOffset="0"/><hp:tr><hp:tc name="" header="0" hasMargin="0" protect="0" editable="0" dirty="0" borderFillIDRef="1"><hp:subList id="" textDirection="HORIZONTAL" lineWrap="BREAK" vertAlign="TOP"><hp:p paraPrIDRef="0" styleIDRef="0"><hp:run charPrIDRef="0"><hp:t>셀앞</hp:t>{b}</hp:run></hp:p><hp:p paraPrIDRef="0" styleIDRef="0"><hp:run charPrIDRef="0"><hp:t>셀끝</hp:t>{e}</hp:run></hp:p></hp:subList><hp:cellAddr colAddr="0" rowAddr="0"/><hp:cellSpan colSpan="1" rowSpan="1"/><hp:cellSz width="1000" height="1000"/><hp:cellMargin left="0" right="0" top="0" bottom="0"/></hp:tc></hp:tr></hp:tbl>"#,
        b = begin(3),
        e = end(3),
    );
    let body = format!(r#"{P}<hp:run charPrIDRef="0">{cell}<hp:t>본문</hp:t></hp:run></hp:p>"#);
    let input = fixture(&body);
    let doc = parse_hwpx(&input).expect("field ending in a later cell paragraph must open");
    let original = boundaries(&field_tokens(&section_xml(&input)));
    let saved = serialize_hwpx(&doc).expect("save");
    assert_eq!(boundaries(&field_tokens(&section_xml(&saved))), original);
    let reopened = parse_hwpx(&saved).expect("reopen");
    let saved2 = serialize_hwpx(&reopened).expect("second save");
    assert_eq!(section_xml(&saved2), section_xml(&saved));
}

#[test]
fn unmatched_field_end_keeps_text_and_is_stable() {
    let cases = [
        // 어느 문단에도 대응 begin 이 없다.
        format!(
            r#"{P}<hp:run charPrIDRef="0"><hp:t>가</hp:t>{b}</hp:run></hp:p>{P}<hp:run charPrIDRef="0"><hp:t>나</hp:t>{e}</hp:run></hp:p>"#,
            b = begin(1),
            e = end(9),
        ),
        // end 가 begin 보다 앞 문단에 있다.
        format!(
            r#"{P}<hp:run charPrIDRef="0"><hp:t>가</hp:t>{e}</hp:run></hp:p>{P}<hp:run charPrIDRef="0"><hp:t>나</hp:t>{b}</hp:run></hp:p>"#,
            b = begin(1),
            e = end(1),
        ),
        // 같은 문단에서 end 가 begin 보다 앞에 있다.
        format!(
            r#"{P}<hp:run charPrIDRef="0">{e}<hp:t>가</hp:t>{b}</hp:run></hp:p>"#,
            b = begin(1),
            e = end(1),
        ),
        // 이미 닫힌 begin 에 end 가 한 번 더 온다.
        format!(
            r#"{P}<hp:run charPrIDRef="0">{b}<hp:t>가</hp:t>{e}</hp:run></hp:p>{P}<hp:run charPrIDRef="0"><hp:t>나</hp:t>{e}</hp:run></hp:p>"#,
            b = begin(1),
            e = end(1),
        ),
    ];
    for (i, body) in cases.iter().enumerate() {
        assert_tolerant_round_trip(&format!("case {i}"), body);
    }
}

/// 짝이 어긋난 필드도 v0.9.3 은 열고 저장한다(#1948 계열). 글은 남고 두 번째 저장은 같아야 한다.
fn assert_tolerant_round_trip(name: &str, body: &str) {
    let input = fixture(body);
    let doc = parse_hwpx(&input).unwrap_or_else(|e| panic!("{name}: {e}"));
    let saved = serialize_hwpx(&doc).unwrap_or_else(|e| panic!("{name}: {e}"));
    let text = |xml: &str| -> String {
        field_tokens(xml)
            .into_iter()
            .filter(|token| !token.starts_with(['B', 'E', 'P', ')', '(']))
            .collect()
    };
    assert_eq!(
        text(&section_xml(&saved)),
        text(&section_xml(&input)),
        "{name}: text"
    );
    let saved2 = serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap();
    assert_eq!(section_xml(&saved2), section_xml(&saved), "{name}: resave");
}

#[test]
fn unclosed_field_begin_keeps_text_and_is_stable() {
    let body = format!(
        r#"{P}<hp:run charPrIDRef="0"><hp:t>가</hp:t>{b}</hp:run></hp:p>{P}<hp:run charPrIDRef="0"><hp:t>나</hp:t></hp:run></hp:p>"#,
        b = begin(1),
    );
    assert_tolerant_round_trip("unclosed", &body);
}

fn paragraph(run: &str) -> String {
    format!(r#"{P}<hp:run charPrIDRef="0">{run}</hp:run></hp:p>"#)
}

fn editable_cross_paragraph_fixture() -> Vec<u8> {
    fixture(&format!(
        "{}{}",
        paragraph(&begin(1)),
        paragraph(&format!("<hp:t>AB</hp:t>{}<hp:t>CD</hp:t>", end(1)))
    ))
}

#[test]
fn c1_field_end_tracks_text_edits_and_paragraph_structure() {
    for (case, expected, paragraph_count) in [
        ("insert_inside", "XYAB", 2),
        ("insert_after", "AB", 2),
        ("insert_at_end", "AB", 2),
        ("delete_inside", "B", 2),
        ("split_inside", "AB", 3),
        ("split_begin", "AB", 3),
        ("merge_begin", "AB", 2),
        ("merge_empty_end", "AB", 1),
        ("merge", "AB", 1),
    ] {
        let input = match case {
            "merge_begin" => fixture(&format!(
                "{}{}{}",
                paragraph(""),
                paragraph(&begin(1)),
                paragraph(&format!("<hp:t>AB</hp:t>{}<hp:t>CD</hp:t>", end(1)))
            )),
            "merge_empty_end" => fixture(&format!(
                "{}{}",
                paragraph(&format!("{}<hp:t>AB</hp:t>", begin(1))),
                paragraph(&end(1))
            )),
            _ => editable_cross_paragraph_fixture(),
        };
        let mut core = rhwp::DocumentCore::from_bytes(&input).unwrap();
        match case {
            "insert_inside" => core.insert_text_native(0, 1, 0, "XY").unwrap(),
            "insert_after" => core.insert_text_native(0, 1, 4, "XY").unwrap(),
            "insert_at_end" => core.insert_text_native(0, 1, 2, "XY").unwrap(),
            "delete_inside" => core.delete_text_native(0, 1, 0, 1).unwrap(),
            "split_inside" => core.split_paragraph_native(0, 1, 1, None).unwrap(),
            "split_begin" => core.split_paragraph_native(0, 0, 0, None).unwrap(),
            "merge" | "merge_begin" | "merge_empty_end" => {
                core.merge_paragraph_native(0, 1).unwrap()
            }
            _ => unreachable!(),
        };
        let saved = core
            .export_hwpx_native()
            .unwrap_or_else(|e| panic!("{case}: {e}"));
        let tokens = field_tokens(&section_xml(&saved));
        assert_eq!(field_content(&tokens), expected, "{case}: saved membership");
        let expected_paragraphs = match case {
            "split_inside" => (0, 2),
            "split_begin" => (0, 2),
            "merge" | "merge_empty_end" => (0, 0),
            _ => (0, 1),
        };
        let mut pi = 0;
        let mut actual_paragraphs = (None, None);
        for token in &tokens {
            if token.starts_with('B') {
                actual_paragraphs.0 = Some(pi);
            }
            if token.starts_with('E') {
                actual_paragraphs.1 = Some(pi);
            }
            if token == ")P" {
                pi += 1;
            }
        }
        assert_eq!(
            actual_paragraphs,
            (Some(expected_paragraphs.0), Some(expected_paragraphs.1)),
            "{case}: marker paragraphs"
        );
        assert_eq!(
            tokens.iter().filter(|t| t.starts_with('B')).count(),
            1,
            "{case}"
        );
        assert_eq!(
            tokens.iter().filter(|t| t.starts_with('E')).count(),
            1,
            "{case}"
        );
        let reopened = parse_hwpx(&saved).unwrap();
        assert_eq!(
            reopened.sections[0].paragraphs.len(),
            paragraph_count,
            "{case}"
        );
        assert_eq!(
            serialize_hwpx(&reopened).unwrap(),
            saved,
            "{case}: second save bytes"
        );
    }
}

#[test]
fn c1_deleted_or_reversed_endpoints_still_save_and_reopen() {
    let input = fixture(&format!(
        "{}{}",
        paragraph(&format!("<hp:t>ZZ</hp:t>{}<hp:t>12</hp:t>", begin(1))),
        paragraph(&format!("<hp:t>AB</hp:t>{}<hp:t>CD</hp:t>", end(1)))
    ));
    let assert_stable = |saved: Vec<u8>, expected: [&str; 2]| {
        let reopened = parse_hwpx(&saved).unwrap();
        let texts: Vec<_> = (reopened.sections[0].paragraphs.iter())
            .map(|p| p.text.as_str().to_string())
            .collect();
        assert_eq!(texts, expected);
        assert_eq!(
            section_xml(&serialize_hwpx(&reopened).unwrap()),
            section_xml(&saved)
        );
    };
    for (para, expected) in [(0, ["Z2", "ABCD"]), (1, ["ZZ12", "AD"])] {
        let mut core = rhwp::DocumentCore::from_bytes(&input).unwrap();
        core.delete_text_native(0, para, 1, 2).unwrap();
        assert_stable(core.export_hwpx_native().unwrap(), expected);
    }

    let mut doc = parse_hwpx(&editable_cross_paragraph_fixture()).unwrap();
    doc.sections[0].paragraphs.swap(0, 1);
    assert_stable(serialize_hwpx(&doc).unwrap(), ["ABCD", ""]);
}

#[test]
fn c1_split_and_merge_keep_fields_nested_inside_a_span() {
    let inner = format!(
        "{}<hp:t>AX</hp:t>{}<hp:t>B</hp:t>{}<hp:t>CD</hp:t>",
        begin(2),
        end(2),
        end(1)
    );
    let input = fixture(&format!("{}{}", paragraph(&begin(1)), paragraph(&inner)));
    for (action, expected) in [
        ("merge", paragraph(&format!("{}{inner}", begin(1)))),
        (
            "split_before",
            format!(
                "{}{}{}",
                paragraph(&begin(1)),
                paragraph(""),
                paragraph(&inner)
            ),
        ),
        (
            "split_inside",
            format!(
                "{}{}{}",
                paragraph(&begin(1)),
                paragraph(&format!("{}<hp:t>A</hp:t>{}", begin(2), end(2))),
                paragraph(&format!("<hp:t>XB</hp:t>{}<hp:t>CD</hp:t>", end(1)))
            ),
        ),
    ] {
        let mut core = rhwp::DocumentCore::from_bytes(&input).unwrap();
        match action {
            "merge" => core.merge_paragraph_native(0, 1).unwrap(),
            "split_before" => core.split_paragraph_native(0, 1, 0, None).unwrap(),
            "split_inside" => core.split_paragraph_native(0, 1, 1, None).unwrap(),
            _ => unreachable!(),
        };
        let saved = core
            .export_hwpx_native()
            .unwrap_or_else(|e| panic!("{action}: {e}"));
        assert_eq!(
            field_tokens(&section_xml(&saved)),
            field_tokens(&section_xml(&fixture(&expected))),
            "{action}"
        );
        assert_eq!(
            serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap(),
            saved,
            "{action}: second save"
        );
    }
}

#[test]
fn c1_field_replacements_and_guide_cleanup_shift_enclosing_endpoint() {
    let body = |value| {
        format!(
            "{}{}",
            paragraph(&begin(1)),
            paragraph(&format!(
                "{}<hp:t>{value}</hp:t>{}<hp:t>B</hp:t>{}<hp:t>CD</hp:t>",
                begin(2),
                end(2),
                end(1)
            ))
        )
    };
    for (guide, expected) in [(false, "XY"), (true, "A")] {
        let input = if guide {
            body("A").replace("안내;", "Direction:wstring:1:A")
        } else {
            body("A")
        };
        let mut core = rhwp::DocumentCore::from_bytes(&fixture(&input)).unwrap();
        if !guide {
            core.set_field_value_by_id(2, "XY").unwrap();
        }
        let saved = core.export_hwpx_native().unwrap();
        assert_eq!(
            field_tokens(&section_xml(&saved).replace("dirty=\"1\"", "dirty=\"0\"")),
            field_tokens(&section_xml(&fixture(&body(expected)))),
            "guide={guide}"
        );
        assert_eq!(serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap(), saved);
    }
}

#[test]
fn c1_formula_replacement_over_a_field_begin_still_saves() {
    let content = format!(
        "{}{}",
        paragraph(&format!("<hp:t>Z</hp:t>{}<hp:t>12</hp:t>", begin(1))),
        paragraph(&format!("<hp:t>AB</hp:t>{}<hp:t>CD</hp:t>", end(1)))
    );
    let mut doc =
        rhwp::wasm_api::HwpDocument::from_bytes(&fixture(&wrapped_field_list("cell", &content)))
            .unwrap();
    doc.evaluate_table_formula(0, 0, 0, 0, 0, "=12345", true)
        .unwrap();
    let saved = doc.export_hwpx_native().unwrap();
    assert!(section_xml(&saved).contains("12345"));
    let resaved = serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap();
    assert_eq!(section_xml(&resaved), section_xml(&saved));
}

#[test]
fn c1_boundary_insert_undo_redo_keeps_membership() {
    for endpoint in ["begin", "end"] {
        let input = fixture(&format!(
            "{}{}",
            paragraph(&format!("<hp:t>ZZ</hp:t>{}<hp:t>12</hp:t>", begin(1))),
            paragraph(&format!("<hp:t>AB</hp:t>{}<hp:t>CD</hp:t>", end(1)))
        ));
        let mut doc = rhwp::wasm_api::HwpDocument::from_bytes(&input).unwrap();
        let para = if endpoint == "begin" { 0 } else { 1 };
        for action in ["insert", "undo", "redo"] {
            if action == "undo" {
                doc.delete_text(0, para, 2, 2).unwrap();
            } else {
                doc.insert_text(0, para, 2, "XY").unwrap();
            }
            let saved = doc
                .export_hwpx_native()
                .unwrap_or_else(|e| panic!("{endpoint}/{action}: {e}"));
            // 시작 바로 뒤에 친 글은 필드 안, 끝 바로 뒤에 친 글은 필드 밖이다.
            let expected = if endpoint == "begin" && action != "undo" {
                "XY12AB"
            } else {
                "12AB"
            };
            assert_eq!(
                field_content(&field_tokens(&section_xml(&saved))),
                expected,
                "{endpoint}/{action}"
            );
            assert_eq!(
                serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap(),
                saved,
                "{endpoint}/{action}: second save"
            );
        }
    }
}

#[test]
fn c1_delete_ending_at_endpoint_keeps_marker() {
    assert_boundary_delete(0, 2, true);
}

#[test]
fn c1_delete_starting_at_endpoint_keeps_marker() {
    assert_boundary_delete(2, 1, false);
}

fn assert_boundary_delete(start: u32, count: u32, removes_inside: bool) {
    for endpoint in ["begin", "end"] {
        let input = fixture(&format!(
            "{}{}",
            paragraph(&format!("<hp:t>ZZ</hp:t>{}<hp:t>12</hp:t>", begin(1))),
            paragraph(&format!("<hp:t>AB</hp:t>{}<hp:t>CD</hp:t>", end(1)))
        ));
        let mut doc = rhwp::wasm_api::HwpDocument::from_bytes(&input).unwrap();
        let para = if endpoint == "begin" { 0 } else { 1 };
        doc.delete_text(0, para, start, count).unwrap();
        let saved = doc
            .export_hwpx_native()
            .unwrap_or_else(|e| panic!("{endpoint}/{start}+{count}: {e}"));
        let expected = match (endpoint, removes_inside) {
            ("begin", true) | ("end", false) => "12AB",
            ("begin", false) => "2AB",
            ("end", true) => "12",
            _ => unreachable!(),
        };
        assert_eq!(
            field_content(&field_tokens(&section_xml(&saved))),
            expected,
            "{endpoint}"
        );
        assert_eq!(serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap(), saved);
    }
}

fn wrapped_field_list(kind: &str, content: &str) -> String {
    let sublist = format!("<hp:subList>{content}</hp:subList>");
    let object = match kind {
        "body" => return content.to_string(),
        "cell" => format!(
            r#"<hp:tbl rowCnt="1" colCnt="1" borderFillIDRef="1"><hp:tr><hp:tc borderFillIDRef="1">{sublist}<hp:cellAddr colAddr="0" rowAddr="0"/><hp:cellSpan colSpan="1" rowSpan="1"/><hp:cellSz width="1000" height="1000"/></hp:tc></hp:tr></hp:tbl>"#
        ),
        "caption" => format!(
            r#"<hp:tbl rowCnt="0" colCnt="0" borderFillIDRef="1"><hp:caption>{sublist}</hp:caption></hp:tbl>"#
        ),
        "drawText" => format!("<hp:rect><hp:drawText>{sublist}</hp:drawText></hp:rect>"),
        "ellipseCaption" => format!("<hp:ellipse><hp:caption>{sublist}</hp:caption></hp:ellipse>"),
        "ellipseText" => format!("<hp:ellipse><hp:drawText>{sublist}</hp:drawText></hp:ellipse>"),
        _ => format!("<hp:ctrl><hp:{kind}>{sublist}</hp:{kind}></hp:ctrl>"),
    };
    paragraph(&object)
}

#[test]
fn c1_c3_adjacent_replacement_preserves_order() {
    c3_adjacent_replacement("A", "B");
}

#[test]
fn c1_c3_empty_field_replacement_preserves_neighbor() {
    c3_adjacent_replacement("", "B");
}

#[test]
fn c1_c3_replacement_preserves_empty_neighbor() {
    c3_adjacent_replacement("A", "");
}

#[test]
fn c1_c3_two_empty_fields_replace_independently() {
    c3_adjacent_replacement("", "");
}

fn c3_adjacent_replacement(first: &str, second: &str) {
    let body = |a: &str| {
        paragraph(&format!(
            "{}<hp:t>{a}</hp:t>{}{}<hp:t>{second}</hp:t>{}",
            begin(1),
            end(1),
            begin(2),
            end(2)
        ))
    };
    let mut doc = rhwp::DocumentCore::from_bytes(&fixture(&body(first))).unwrap();
    doc.set_field_value_by_id(1, "XY").unwrap();
    let saved = doc.export_hwpx_native().unwrap();
    // 값을 채운 필드는 dirty 가 선다(한컴과 같다).
    assert_eq!(
        field_tokens(&section_xml(&saved).replace("dirty=\"1\"", "dirty=\"0\"")),
        field_tokens(&section_xml(&fixture(&body("XY")))),
        "first={first:?} second={second:?}"
    );
    let reopened = parse_hwpx(&saved).unwrap();
    let ranges = reopened.sections[0].paragraphs[0].field_ranges.as_slice();
    assert_eq!(
        ranges
            .iter()
            .map(|r| (r.start_char_idx, r.end_char_idx))
            .collect::<Vec<_>>(),
        vec![(0, 2), (2, 2 + second.chars().count())]
    );
    assert_eq!(serialize_hwpx(&reopened).unwrap(), saved);
}

#[test]
fn c1_c3_typing_at_adjacent_and_empty_markers_uses_one_slot() {
    for (first, second) in [("A", "B"), ("", "")] {
        let input = fixture(&paragraph(&format!(
            "{}<hp:t>{first}</hp:t>{}{}<hp:t>{second}</hp:t>{}",
            begin(1),
            end(1),
            begin(2),
            end(2)
        )));
        let mut doc = rhwp::wasm_api::HwpDocument::from_bytes(&input).unwrap();
        let position = u32::try_from(first.chars().count()).unwrap();
        doc.insert_text(0, 0, position, "Q").unwrap();
        let saved = doc.export_hwpx_native().unwrap();
        let expected = if first.is_empty() {
            paragraph(&format!(
                "{}<hp:t>Q</hp:t>{}{}{}",
                begin(1),
                end(1),
                begin(2),
                end(2)
            ))
        } else {
            paragraph(&format!(
                "{}<hp:t>A</hp:t>{}<hp:t>Q</hp:t>{}<hp:t>B</hp:t>{}",
                begin(1),
                end(1),
                begin(2),
                end(2)
            ))
        };
        assert_eq!(
            field_tokens(&section_xml(&saved)),
            field_tokens(&section_xml(&fixture(&expected)))
        );
        assert_eq!(serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap(), saved);
    }
}

fn c3_boundary_fixture() -> Vec<u8> {
    fixture(&format!(
        "{}{}",
        paragraph(&format!("<hp:t>ZZ</hp:t>{}<hp:t>12</hp:t>", begin(1))),
        paragraph(&format!("<hp:t>AB</hp:t>{}<hp:t>CD</hp:t>", end(1)))
    ))
}

#[test]
fn c1_c3_delete_inverse_at_begin() {
    c3_delete_inverse(0, 0, "ZZ");
}

#[test]
fn c1_c3_delete_inverse_at_end() {
    c3_delete_inverse(1, 2, "CD");
}

fn c3_delete_inverse(para: u32, pos: u32, text: &str) {
    let mut doc = rhwp::wasm_api::HwpDocument::from_bytes(&c3_boundary_fixture()).unwrap();
    let before = doc.save_snapshot_native();
    doc.delete_text(0, para, pos, 2).unwrap();
    let deleted = doc.export_hwpx_native().unwrap();
    assert_eq!(
        serialize_hwpx(&parse_hwpx(&deleted).unwrap()).unwrap(),
        deleted
    );
    let after = doc.save_snapshot_native();
    doc.restore_snapshot_native(before).unwrap();
    let saved = doc.export_hwpx_native().unwrap();
    assert_eq!(field_content(&field_tokens(&section_xml(&saved))), "12AB");
    assert_eq!(serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap(), saved);
    doc.restore_snapshot_native(after).unwrap();
    assert_eq!(doc.export_hwpx_native().unwrap(), deleted);
    doc.restore_snapshot_native(before).unwrap();
    assert_eq!(doc.export_hwpx_native().unwrap(), saved);

    doc.delete_text(0, para, pos, 2).unwrap();
    doc.insert_text(0, para, pos, text).unwrap();
    let normal = doc.export_hwpx_native().unwrap();
    let expected = if para == 0 { "ZZ12AB" } else { "12AB" };
    assert_eq!(
        field_content(&field_tokens(&section_xml(&normal))),
        expected
    );
    assert_eq!(
        serialize_hwpx(&parse_hwpx(&normal).unwrap()).unwrap(),
        normal
    );
}

#[test]
fn c1_c3_insert_inverse_and_redo_at_each_boundary() {
    for para in [0, 1] {
        let mut doc = rhwp::wasm_api::HwpDocument::from_bytes(&c3_boundary_fixture()).unwrap();
        let original = doc.export_hwpx_native().unwrap();
        let original_markers = doc.document().sections[0].paragraphs
            [usize::try_from(para).unwrap()]
        .field_ranges
        .clone();
        let original_offsets = doc.document().sections[0].paragraphs
            [usize::try_from(para).unwrap()]
        .char_offsets
        .as_slice()
        .to_vec();
        let before = doc.save_snapshot_native();
        doc.insert_text(0, para, 2, "XY").unwrap();
        let inserted = doc.export_hwpx_native().unwrap();
        let expected = if para == 0 { "XY12AB" } else { "12AB" };
        assert_eq!(
            field_content(&field_tokens(&section_xml(&inserted))),
            expected
        );
        assert_eq!(
            serialize_hwpx(&parse_hwpx(&inserted).unwrap()).unwrap(),
            inserted
        );
        let after = doc.save_snapshot_native();
        doc.restore_snapshot_native(before).unwrap();
        let restored = doc.export_hwpx_native().unwrap();
        assert_eq!(
            field_tokens(&section_xml(&restored)),
            field_tokens(&section_xml(&original))
        );
        let owner = &doc.document().sections[0].paragraphs[usize::try_from(para).unwrap()];
        assert_eq!(
            format!("{:?}", owner.field_ranges),
            format!("{original_markers:?}")
        );
        assert_eq!(owner.char_offsets.as_slice(), original_offsets);
        assert_eq!(
            serialize_hwpx(&parse_hwpx(&restored).unwrap()).unwrap(),
            restored
        );
        doc.restore_snapshot_native(after).unwrap();
        assert_eq!(doc.export_hwpx_native().unwrap(), inserted);
    }
}

#[test]
fn c1_c3_collapsed_adjacent_markers_have_exact_inverse() {
    let body = paragraph(&format!(
        "{}<hp:t>A</hp:t>{}{}<hp:t>B</hp:t>{}",
        begin(1),
        end(1),
        begin(2),
        end(2)
    ));
    for (start, count) in [(0, 1), (1, 1), (0, 2)] {
        let mut doc = rhwp::wasm_api::HwpDocument::from_bytes(&fixture(&body)).unwrap();
        let original = doc.export_hwpx_native().unwrap();
        let before = doc.save_snapshot_native();
        doc.delete_text(0, 0, start, count).unwrap();
        let deleted = doc.export_hwpx_native().unwrap();
        assert_eq!(
            serialize_hwpx(&parse_hwpx(&deleted).unwrap()).unwrap(),
            deleted
        );
        let after = doc.save_snapshot_native();
        doc.restore_snapshot_native(before).unwrap();
        assert_eq!(doc.export_hwpx_native().unwrap(), original);
        let saved = doc.export_hwpx_native().unwrap();
        assert_eq!(serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap(), saved);
        doc.restore_snapshot_native(after).unwrap();
        doc.restore_snapshot_native(before).unwrap();
        assert_eq!(doc.export_hwpx_native().unwrap(), original);
    }
}

#[test]
fn c1_c3_cell_merge_preserves_whole_paragraphs() {
    let content = format!(
        "{}{}{}",
        paragraph(&begin(1)),
        paragraph("<hp:t>HEADTAIL</hp:t>"),
        paragraph(&end(1))
    );
    let cell = |col: u16, inner: &str| {
        format!(
            r#"<hp:tc borderFillIDRef="1"><hp:subList>{inner}</hp:subList><hp:cellAddr colAddr="{col}" rowAddr="0"/><hp:cellSpan colSpan="1" rowSpan="1"/><hp:cellSz width="1000" height="1000"/></hp:tc>"#
        )
    };
    let body = paragraph(&format!(
        r#"<hp:tbl rowCnt="1" colCnt="2" borderFillIDRef="1"><hp:tr>{}{}</hp:tr></hp:tbl>"#,
        cell(0, &paragraph("<hp:t>PRIMARY</hp:t>")),
        cell(1, &content)
    ));
    let mut doc = rhwp::DocumentCore::from_bytes(&fixture(&body)).unwrap();
    doc.merge_table_cells_native(0, 0, 0, 0, 0, 0, 1).unwrap();
    let saved = doc.export_hwpx_native().unwrap();
    assert_eq!(
        field_content(&field_tokens(&section_xml(&saved))),
        "HEADTAIL"
    );
    assert_eq!(serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap(), saved);
}

#[test]
fn c1_c3_split_at_adjacent_empty_fields_preserves_sequence() {
    let input = fixture(&paragraph(&format!(
        "{}{}{}{}",
        begin(1),
        end(1),
        begin(2),
        end(2)
    )));
    let mut doc = rhwp::wasm_api::HwpDocument::from_bytes(&input).unwrap();
    let original = field_tokens(&section_xml(&doc.export_hwpx_native().unwrap()));
    let before = doc.save_snapshot_native();
    doc.split_paragraph(0, 0, 0, None).unwrap();
    let split = doc.export_hwpx_native().unwrap();
    assert_eq!(serialize_hwpx(&parse_hwpx(&split).unwrap()).unwrap(), split);
    doc.merge_paragraph(0, 1).unwrap();
    let merged = doc.export_hwpx_native().unwrap();
    assert_eq!(field_tokens(&section_xml(&merged)), original);
    assert_eq!(
        serialize_hwpx(&parse_hwpx(&merged).unwrap()).unwrap(),
        merged
    );
    doc.restore_snapshot_native(before).unwrap();
    let restored = doc.export_hwpx_native().unwrap();
    assert_eq!(field_tokens(&section_xml(&restored)), original);
    assert_eq!(
        serialize_hwpx(&parse_hwpx(&restored).unwrap()).unwrap(),
        restored
    );
}

#[test]
fn c1_clipboard_owns_complete_fields_and_remaps_each_paste() {
    for prefix in ["", "ZZ"] {
        let body = format!(
            "{}{}",
            paragraph(&format!(
                "<hp:t>{prefix}</hp:t>{}<hp:t>A</hp:t>{}<hp:t>CD</hp:t>",
                begin(1),
                end(1)
            )),
            paragraph("<hp:t>TARGET</hp:t>")
        );
        let mut doc = rhwp::DocumentCore::from_bytes(&fixture(&body)).unwrap();
        doc.copy_selection_native(0, 0, prefix.len(), 0, prefix.len() + 1)
            .unwrap();
        for expected in [2, 3] {
            doc.paste_internal_native(0, 1, 0).unwrap();
            let saved = doc.export_hwpx_native().unwrap();
            let parsed = parse_hwpx(&saved).unwrap();
            let fields: Vec<_> = parsed.sections[0]
                .paragraphs
                .iter()
                .flat_map(|p| p.controls.iter())
                .filter_map(|c| match c {
                    Control::Field(f) => Some(f.field_id),
                    _ => None,
                })
                .collect();
            assert_eq!(fields.len(), expected);
            assert_eq!(
                fields
                    .iter()
                    .collect::<std::collections::HashSet<_>>()
                    .len(),
                expected
            );
            assert_eq!(serialize_hwpx(&parsed).unwrap(), saved);
        }
    }
}

#[test]
fn c1_fragment_omits_unselected_control_subtrees() {
    let table = wrapped_field_list(
        "cell",
        &paragraph(&format!("{}<hp:t>SECRET</hp:t>{}", begin(1), end(1))),
    );
    let body = table.replacen("</hp:tbl>", "</hp:tbl><hp:t>ZZ</hp:t>", 1);
    let input = fixture(&format!("{body}{}", paragraph("<hp:t>TARGET</hp:t>")));
    let mut doc = rhwp::DocumentCore::from_bytes(&input).unwrap();
    doc.copy_selection_native(0, 0, 1, 0, 2).unwrap();
    doc.paste_internal_native(0, 1, 0).unwrap();
    assert_eq!(
        doc.document().sections[0].paragraphs[1].text.as_str(),
        "ZTARGET"
    );
    assert!(doc.document().sections[0].paragraphs[1].controls.is_empty());
    let saved = doc.export_hwpx_native().unwrap();
    assert_eq!(section_xml(&saved).matches("<hp:fieldBegin ").count(), 1);
    assert_eq!(serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap(), saved);
}

#[test]
fn c1_selected_table_keeps_subtree_with_fresh_ids_on_each_paste() {
    let table = wrapped_field_list(
        "cell",
        &paragraph(&format!("{}<hp:t>SECRET</hp:t>{}", begin(1), end(1))),
    );
    let body = table.replacen("</hp:tbl>", "</hp:tbl><hp:t>ZZ</hp:t>", 1);
    let mut doc = rhwp::DocumentCore::from_bytes(&fixture(&format!(
        "{body}{}",
        paragraph("<hp:t>TARGET</hp:t>")
    )))
    .unwrap();
    doc.copy_selection_native(0, 0, 0, 0, 2).unwrap();
    for count in [2, 3] {
        doc.paste_internal_native(0, 1, 0).unwrap();
        let saved = doc.export_hwpx_native().unwrap();
        assert_eq!(
            doc.document().sections[0].paragraphs[1].controls.len(),
            count - 1
        );
        let fields = doc.collect_all_fields();
        assert_eq!(fields.len(), count);
        assert_eq!(
            fields
                .iter()
                .map(|field| field.field.field_id)
                .collect::<std::collections::HashSet<_>>()
                .len(),
            count
        );
        assert!(fields.iter().all(|field| field.value == "SECRET"));
        let resaved = serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap();
        assert_eq!(section_xml(&resaved), section_xml(&saved));
    }
}

#[test]
fn c1_cell_selection_copies_text_without_the_ancestor_table() {
    let table = wrapped_field_list(
        "cell",
        &paragraph(&format!("{}<hp:t>SECRET</hp:t>{}", begin(1), end(1))),
    );
    let mut doc = rhwp::DocumentCore::from_bytes(&fixture(&format!(
        "{table}{}",
        paragraph("<hp:t>TARGET</hp:t>")
    )))
    .unwrap();
    doc.copy_selection_in_cell_native(0, 0, 0, 0, 0, 0, 0, 3)
        .unwrap();
    doc.paste_internal_native(0, 1, 0).unwrap();
    let target = &doc.document().sections[0].paragraphs[1];
    assert_eq!(target.text.as_str(), "SECTARGET");
    assert!(!target
        .controls
        .iter()
        .any(|control| matches!(control, Control::Table(_))));
    let saved = doc.export_hwpx_native().unwrap();
    assert_eq!(serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap(), saved);
}

#[test]
fn c1_clipboard_partial_fields_contribute_text_without_endpoints() {
    let mut doc = rhwp::DocumentCore::from_bytes(&c3_boundary_fixture()).unwrap();
    doc.copy_selection_native(0, 0, 3, 1, 1).unwrap();
    doc.paste_internal_native(0, 1, 4).unwrap();
    let saved = doc.export_hwpx_native().unwrap();
    assert_eq!(
        doc.document().sections[0]
            .paragraphs
            .iter()
            .flat_map(|p| &p.controls)
            .filter(|c| matches!(c, Control::Field(_)))
            .count(),
        1
    );
    assert_eq!(
        doc.document().sections[0].paragraphs[1].text.as_str(),
        "ABCD2"
    );
    assert_eq!(serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap(), saved);
}

#[test]
fn c1_clipboard_spanning_fields_keep_one_owner_in_body_and_cell() {
    for in_cell in [false, true] {
        let body = format!(
            "{}{}{}",
            paragraph(&format!("<hp:t>ZZ</hp:t>{}<hp:t>12</hp:t>", begin(1))),
            paragraph(&format!("<hp:t>AB</hp:t>{}<hp:t>CD</hp:t>", end(1))),
            paragraph("<hp:t>TARGET</hp:t>")
        );
        let input = if in_cell {
            wrapped_field_list("cell", &body)
        } else {
            body
        };
        let mut doc = rhwp::DocumentCore::from_bytes(&fixture(&input)).unwrap();
        if in_cell {
            doc.copy_selection_in_cell_native(0, 0, 0, 0, 0, 2, 1, 2)
                .unwrap();
            doc.paste_internal_in_cell_native(0, 0, 0, 0, 2, 0).unwrap();
        } else {
            doc.copy_selection_native(0, 0, 2, 1, 2).unwrap();
            doc.paste_internal_native(0, 2, 0).unwrap();
        }
        let saved = doc.export_hwpx_native().unwrap();
        let xml = section_xml(&saved);
        assert_eq!(xml.matches("<hp:fieldBegin ").count(), 2);
        assert_eq!(xml.matches("<hp:fieldEnd ").count(), 2);
        assert_eq!(serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap(), saved);
    }
}

#[test]
fn c1_clipboard_repeated_fragment_assigns_four_new_field_identities() {
    let fields = format!(
        "{}<hp:t>A</hp:t>{}{}<hp:t>B</hp:t>{}",
        begin(1),
        end(1),
        begin(2),
        end(2)
    );
    let body = format!("{}{}", paragraph(&fields), paragraph("<hp:t>TARGET</hp:t>"));
    let mut doc = rhwp::DocumentCore::from_bytes(&fixture(&body)).unwrap();
    doc.copy_selection_native(0, 0, 0, 0, 2).unwrap();
    doc.paste_internal_native(0, 1, 0).unwrap();
    doc.paste_internal_native(0, 1, 0).unwrap();
    let pasted: Vec<_> = doc.document().sections[0].paragraphs[1]
        .controls
        .iter()
        .filter_map(|c| match c {
            Control::Field(f) => Some(f.field_id),
            _ => None,
        })
        .collect();
    assert_eq!(pasted.len(), 4);
    assert_eq!(
        pasted
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        4
    );
    let saved = doc.export_hwpx_native().unwrap();
    assert_eq!(serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap(), saved);
}

#[test]
fn c2_cross_paragraph_acceptance_matches_serialized_lists() {
    let content = format!(
        "{}{}",
        paragraph(&format!("{}<hp:t>HEAD</hp:t>", begin(1))),
        paragraph(&format!("<hp:t>TAIL</hp:t>{}", end(1)))
    );
    for kind in [
        "header",
        "footer",
        "footNote",
        "endNote",
        "hiddenComment",
        "ellipseCaption",
        "ellipseText",
    ] {
        assert_tolerant_round_trip(kind, &wrapped_field_list(kind, &content));
    }
    let nested = wrapped_field_list("header", &wrapped_field_list("cell", &content));
    assert_tolerant_round_trip("header cell", &nested);
    for kind in ["body", "cell", "caption", "drawText"] {
        let input = fixture(&wrapped_field_list(kind, &content));
        let doc = parse_hwpx(&input).unwrap();
        let saved = serialize_hwpx(&doc).unwrap_or_else(|e| panic!("{kind}: {e}"));
        assert_eq!(
            field_tokens(&section_xml(&saved)),
            field_tokens(&section_xml(&input)),
            "{kind}"
        );
        assert_eq!(
            serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap(),
            saved,
            "{kind}: second save"
        );
    }
}

#[test]
fn c2_unclosed_begins_keep_text_in_every_list_kind() {
    let content = paragraph(&format!("{}<hp:t>HEAD</hp:t>", begin(1)));
    for kind in [
        "body",
        "cell",
        "caption",
        "drawText",
        "header",
        "footer",
        "footNote",
        "endNote",
        "hiddenComment",
        "ellipseCaption",
        "ellipseText",
    ] {
        assert_tolerant_round_trip(kind, &wrapped_field_list(kind, &content));
    }
}

fn count_all_tables(paras: &[rhwp::model::paragraph::Paragraph]) -> usize {
    paras
        .iter()
        .map(|p| {
            p.controls
                .iter()
                .map(|c| match c {
                    Control::Table(t) => {
                        1 + t
                            .cells
                            .iter()
                            .map(|cell| count_all_tables(&cell.paragraphs))
                            .sum::<usize>()
                    }
                    _ => 0,
                })
                .sum::<usize>()
        })
        .sum()
}

fn count_all_fields_recursive(paras: &[rhwp::model::paragraph::Paragraph]) -> usize {
    paras
        .iter()
        .map(|p| {
            p.controls
                .iter()
                .map(|c| match c {
                    Control::Field(_) => 1,
                    Control::Table(t) => t
                        .cells
                        .iter()
                        .map(|cell| count_all_fields_recursive(&cell.paragraphs))
                        .sum(),
                    _ => 0,
                })
                .sum::<usize>()
        })
        .sum()
}

fn table_with_secret_field() -> String {
    wrapped_field_list(
        "cell",
        &paragraph(&format!("{}<hp:t>SECRET</hp:t>{}", begin(1), end(1))),
    )
}

#[test]
fn c1_boundary_copy_previous_paragraph_to_table_paragraph_start() {
    let table_with_tail =
        table_with_secret_field().replacen("</hp:tbl>", "</hp:tbl><hp:t>ZZ</hp:t>", 1);
    let body = format!(
        "{}{}{}",
        paragraph("<hp:t>BEFORE</hp:t>"),
        table_with_tail,
        paragraph("<hp:t>TARGET</hp:t>")
    );
    let mut doc = rhwp::DocumentCore::from_bytes(&fixture(&body)).unwrap();
    doc.copy_selection_native(0, 0, 0, 1, 0).unwrap();
    assert_eq!(doc.get_clipboard_text_native(), "BEFORE\n");
    doc.paste_internal_native(0, 2, 0).unwrap();
    let saved = doc.export_hwpx_native().unwrap();
    let parsed = parse_hwpx(&saved).unwrap();
    assert_eq!(count_all_tables(&parsed.sections[0].paragraphs), 1);
    assert_eq!(
        count_all_fields_recursive(&parsed.sections[0].paragraphs),
        1
    );
    assert_eq!(serialize_hwpx(&parsed).unwrap(), saved);
}

#[test]
fn c1_leading_table_cut_paste_parity_preserves_single_table_and_field() {
    for end_offset in [1usize, 2usize] {
        let table_with_tail =
            table_with_secret_field().replacen("</hp:tbl>", "</hp:tbl><hp:t>ZZ</hp:t>", 1);
        let body = format!("{}{}", table_with_tail, paragraph("<hp:t>TARGET</hp:t>"));
        let mut doc = rhwp::wasm_api::HwpDocument::from_bytes(&fixture(&body)).unwrap();
        doc.copy_selection(0, 0, 0, 0, u32::try_from(end_offset).unwrap())
            .unwrap();
        doc.delete_range(0, 0, 0, 0, u32::try_from(end_offset).unwrap())
            .unwrap();
        let after_cut = doc.export_hwpx_native().unwrap();
        let parsed_cut = parse_hwpx(&after_cut).unwrap();
        assert_eq!(
            count_all_tables(&parsed_cut.sections[0].paragraphs),
            0,
            "end_offset={end_offset}: cut must remove the copied leading table"
        );
        assert_eq!(
            count_all_fields_recursive(&parsed_cut.sections[0].paragraphs),
            0,
            "end_offset={end_offset}: cut must remove the table field subtree"
        );
        assert_eq!(serialize_hwpx(&parsed_cut).unwrap(), after_cut);

        doc.paste_internal(0, 1, 0).unwrap();
        let after_paste = doc.export_hwpx_native().unwrap();
        let parsed_paste = parse_hwpx(&after_paste).unwrap();
        assert_eq!(
            count_all_tables(&parsed_paste.sections[0].paragraphs),
            1,
            "end_offset={end_offset}: paste must restore one table"
        );
        assert_eq!(
            count_all_fields_recursive(&parsed_paste.sections[0].paragraphs),
            1,
            "end_offset={end_offset}: paste must restore one field"
        );
        assert_eq!(serialize_hwpx(&parsed_paste).unwrap(), after_paste);
    }
}

#[test]
fn c1_cut_previous_paragraph_ending_at_table_paragraph_start() {
    let table_with_tail =
        table_with_secret_field().replacen("</hp:tbl>", "</hp:tbl><hp:t>ZZ</hp:t>", 1);
    let body = format!(
        "{}{}{}",
        paragraph("<hp:t>BEFORE</hp:t>"),
        table_with_tail,
        paragraph("<hp:t>TARGET</hp:t>")
    );
    let mut doc = rhwp::wasm_api::HwpDocument::from_bytes(&fixture(&body)).unwrap();
    doc.copy_selection(0, 0, 0, 1, 0).unwrap();
    doc.delete_range(0, 0, 0, 1, 0).unwrap();
    let after_cut = doc.export_hwpx_native().unwrap();
    let parsed_cut = parse_hwpx(&after_cut).unwrap();
    assert_eq!(count_all_tables(&parsed_cut.sections[0].paragraphs), 1);
    assert_eq!(
        count_all_fields_recursive(&parsed_cut.sections[0].paragraphs),
        1
    );
    assert_eq!(serialize_hwpx(&parsed_cut).unwrap(), after_cut);

    doc.paste_internal(0, 1, 0).unwrap();
    let after_paste = doc.export_hwpx_native().unwrap();
    let parsed_paste = parse_hwpx(&after_paste).unwrap();
    assert_eq!(count_all_tables(&parsed_paste.sections[0].paragraphs), 1);
    assert_eq!(
        count_all_fields_recursive(&parsed_paste.sections[0].paragraphs),
        1
    );
    assert_eq!(serialize_hwpx(&parsed_paste).unwrap(), after_paste);
}

#[test]
fn c1_adjacent_disjoint_copies_partition_shared_boundary_table() {
    let table_with_tail =
        table_with_secret_field().replacen("</hp:tbl>", "</hp:tbl><hp:t>ZZ</hp:t>", 1);
    let body = format!(
        "{}{}{}",
        paragraph("<hp:t>BEFORE</hp:t>"),
        table_with_tail,
        paragraph("<hp:t>TARGET</hp:t>")
    );
    let mut doc = rhwp::DocumentCore::from_bytes(&fixture(&body)).unwrap();
    doc.copy_selection_native(0, 0, 0, 1, 0).unwrap();
    doc.paste_internal_native(0, 2, 0).unwrap();
    let target_para = doc.document().sections[0].paragraphs.len() - 1;
    doc.copy_selection_native(0, 1, 0, 1, 1).unwrap();
    doc.paste_internal_native(0, target_para, 0).unwrap();
    let saved = doc.export_hwpx_native().unwrap();
    let parsed = parse_hwpx(&saved).unwrap();
    assert_eq!(count_all_tables(&parsed.sections[0].paragraphs), 2);
    assert_eq!(
        count_all_fields_recursive(&parsed.sections[0].paragraphs),
        2
    );
    assert_eq!(serialize_hwpx(&parsed).unwrap(), saved);
}

// ── C7: atomic command-inverse refusal, end-boundary empty field, size-changing direct restore ──

#[test]
fn c7_size_changing_direct_char_shape_restore_reflows_body_and_cells() {
    let cell_table = |content: &str| {
        paragraph(&format!(
            r#"<hp:tbl rowCnt="1" colCnt="1" borderFillIDRef="1"><hp:tr><hp:tc borderFillIDRef="1"><hp:subList>{content}</hp:subList><hp:cellAddr colAddr="0" rowAddr="0"/><hp:cellSpan colSpan="1" rowSpan="1"/><hp:cellSz width="30000" height="1000"/></hp:tc></hp:tr></hp:tbl>"#
        ))
    };
    let body = format!(
        "{}{}",
        paragraph("<hp:t>AB</hp:t>"),
        cell_table(&paragraph("<hp:t>AB</hp:t>"))
    );
    #[derive(Clone, Copy, Debug)]
    enum Target {
        Body,
        Cell,
        CellPath,
    }
    let apply = |doc: &mut rhwp::DocumentCore, target: Target, props: &str| match target {
        Target::Body => doc.apply_char_format_native(0, 0, 0, 2, props).map(|_| ()),
        Target::Cell => doc
            .apply_char_format_in_cell_native(0, 1, 0, 0, 0, 0, 2, props)
            .map(|_| ()),
        Target::CellPath => doc
            .apply_char_format_in_cell_by_path(0, 1, &[(0, 0, 0)], 0, 2, props)
            .map(|_| ()),
    };
    let line = |doc: &rhwp::DocumentCore, target: Target| {
        let para = &doc.document().sections[0].paragraphs;
        let seg = match target {
            Target::Body => &para[0].line_segs[0],
            Target::Cell | Target::CellPath => match &para[1].controls[0] {
                Control::Table(table) => &table.cells[0].paragraphs[0].line_segs[0],
                _ => panic!("table control expected"),
            },
        };
        (seg.line_height, seg.text_height, seg.baseline_distance)
    };
    for target in [Target::Body, Target::Cell, Target::CellPath] {
        // Reference: back to the original size through the size-modifying path.
        let mut reference = rhwp::DocumentCore::from_bytes(&fixture(&body)).unwrap();
        apply(&mut reference, target, r#"{"fontSize":3600}"#).unwrap();
        let grown = line(&reference, target);
        apply(&mut reference, target, r#"{"fontSize":1000}"#).unwrap();
        let restored = line(&reference, target);
        assert!(
            grown.0 > restored.0,
            "{target:?}: 36pt line must be taller ({grown:?} vs {restored:?})"
        );

        // A direct charShapeId restore that shrinks the size must reflow the same way.
        let mut doc = rhwp::DocumentCore::from_bytes(&fixture(&body)).unwrap();
        let original_id = doc
            .get_char_properties_at_native(0, 0, 0)
            .unwrap()
            .split("\"charShapeId\":")
            .nth(1)
            .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
            .map(str::to_string)
            .unwrap();
        apply(&mut doc, target, r#"{"fontSize":3600}"#).unwrap();
        assert_eq!(line(&doc, target), grown, "{target:?}");
        let id: u32 = original_id.parse().unwrap();
        match target {
            Target::Body => doc.set_char_shape_id_native(0, 0, 0, 2, id),
            Target::Cell => doc.set_char_shape_id_in_cell_native(0, 1, 0, 0, 0, 0, 2, id),
            Target::CellPath => doc.set_char_shape_id_in_cell_by_path(0, 1, &[(0, 0, 0)], 0, 2, id),
        }
        .unwrap();
        assert_eq!(
            line(&doc, target),
            restored,
            "{target:?}: direct restore left stale line segments"
        );
        let saved = doc.export_hwpx_native().unwrap();
        assert_eq!(
            serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap(),
            saved,
            "{target:?}"
        );
    }
}

/// 병합을 되돌린 저장본은 병합 전과 문단·필드·글 순서가 같아야 한다.
#[test]
fn merge_undo_restores_a_field_that_spanned_the_two_paragraphs() {
    let two = |first: &str, second: &str| format!("{}{}", paragraph(first), paragraph(second));
    let text = |value: &str| format!("<hp:t>{value}</hp:t>");
    let cases = [
        (
            "end inside",
            two(
                &format!("{}{}{}", text("ZZ"), begin(1), text("12")),
                &format!("{}{}{}", text("AB"), end(1), text("CD")),
            ),
        ),
        (
            "end first",
            two(
                &format!("{}{}{}", text("ZZ"), begin(1), text("12")),
                &format!("{}{}", end(1), text("CD")),
            ),
        ),
        (
            "end last",
            two(
                &format!("{}{}", begin(1), text("12")),
                &format!("{}{}", text("AB"), end(1)),
            ),
        ),
        (
            "empty tail",
            two(&format!("{}{}", begin(1), text("12")), &end(1)),
        ),
        (
            "empty field",
            two(
                &format!("{}{}", text("12"), begin(1)),
                &format!("{}{}", end(1), text("CD")),
            ),
        ),
        (
            "closed neighbour",
            two(
                &format!(
                    "{}{}{}{}{}",
                    begin(2),
                    text("1"),
                    end(2),
                    begin(1),
                    text("2")
                ),
                &format!("{}{}{}{}{}", text("A"), end(1), begin(3), text("B"), end(3)),
            ),
        ),
        (
            "next field starts after the tail text",
            format!(
                "{}{}{}",
                paragraph(&format!("{}{}", begin(1), text("12"))),
                paragraph(&format!("{}{}{}{}", text("A"), end(1), text("C"), begin(3))),
                paragraph(&format!("{}{}", text("B"), end(3)))
            ),
        ),
        (
            "next field starts in an empty tail",
            format!(
                "{}{}{}",
                paragraph(&format!("{}{}", begin(1), text("12"))),
                paragraph(&format!("{}{}", end(1), begin(3))),
                paragraph(&format!("{}{}", text("B"), end(3)))
            ),
        ),
    ];
    for (name, body) in cases {
        let mut doc = rhwp::wasm_api::HwpDocument::from_bytes(&fixture(&body)).unwrap();
        let original = doc.export_hwpx_native().unwrap();
        let at = doc.document().sections[0].paragraphs[0]
            .text
            .chars()
            .count() as u32;
        let merged: serde_json::Value =
            serde_json::from_str(&doc.merge_paragraph(0, 1).unwrap()).unwrap();
        doc.split_paragraph(0, 0, at, Some(merged["removedParaMeta"].to_string()))
            .unwrap();
        let restored = doc.export_hwpx_native().unwrap();
        assert_eq!(
            field_tokens(&section_xml(&restored)),
            field_tokens(&section_xml(&original)),
            "{name}"
        );
        let resaved = serialize_hwpx(&parse_hwpx(&restored).unwrap()).unwrap();
        assert_eq!(
            field_tokens(&section_xml(&resaved)),
            field_tokens(&section_xml(&original)),
            "{name}: resave"
        );
    }
}

/// 필드 일부만 복사하면 글만 간다. 짝 없는 표지를 붙여 원본 필드를 망가뜨리지 않는다.
#[test]
fn copying_part_of_a_spanning_field_pastes_no_unpaired_marker() {
    let body = format!(
        "{}{}{}",
        paragraph(&format!("<hp:t>ZZ</hp:t>{}<hp:t>12</hp:t>", begin(1))),
        paragraph(&format!("<hp:t>AB</hp:t>{}<hp:t>CD</hp:t>", end(1))),
        paragraph("<hp:t>TARGET</hp:t>")
    );
    // (선택, 붙인 뒤 필드 수)
    for ((from, to), fields) in [
        (((0, 0), (0, 4)), 1),
        (((0, 3), (1, 1)), 1),
        (((0, 3), (1, 4)), 1),
        (((1, 0), (1, 4)), 1),
        (((0, 0), (1, 4)), 2),
    ] {
        let mut doc = rhwp::DocumentCore::from_bytes(&fixture(&body)).unwrap();
        doc.copy_selection_native(0, from.0, from.1, to.0, to.1)
            .unwrap();
        doc.paste_internal_native(0, 2, 0).unwrap();
        let xml = section_xml(&doc.export_hwpx_native().unwrap());
        assert_eq!(
            xml.matches("<hp:fieldBegin ").count(),
            fields,
            "{from:?}..{to:?}"
        );
        assert_eq!(
            xml.matches("<hp:fieldEnd ").count(),
            fields,
            "{from:?}..{to:?}"
        );
    }
}

/// 본문·셀·중첩 셀에서 같은 편집을 글자 자리와 논리 캐럿 두 경로로 실행한다.
struct Editor {
    doc: rhwp::DocumentCore,
    depth: usize,
    logical: bool,
}

type Range = ((usize, usize), (usize, usize));

impl Editor {
    fn open(content: &str, depth: usize, logical: bool) -> Self {
        let body = (0..depth).fold(content.to_string(), |inner, _| {
            wrapped_field_list("cell", &inner)
        });
        let doc = rhwp::DocumentCore::from_bytes(&fixture(&body)).unwrap();
        Self {
            doc,
            depth,
            logical,
        }
    }

    fn path(&self, para: usize) -> Vec<(usize, usize, usize)> {
        let mut path = vec![(0, 0, 0); self.depth];
        if let Some(last) = path.last_mut() {
            last.2 = para;
        }
        path
    }

    fn copy(&mut self, ((sp, so), (ep, eo)): Range) {
        let path = self.path(0);
        match (self.depth, self.logical) {
            (0, false) => self.doc.copy_selection_native(0, sp, so, ep, eo),
            (0, true) => self.doc.copy_selection_logical_native(0, sp, so, ep, eo),
            (_, false) => {
                (self.doc).copy_selection_in_cell_by_path_native(0, 0, &path, sp, so, ep, eo)
            }
            (_, true) => (self.doc)
                .copy_selection_in_cell_by_path_logical_native(0, 0, &path, sp, so, ep, eo),
        }
        .unwrap();
    }

    fn delete(&mut self, ((sp, so), (ep, eo)): Range) {
        let path = self.path(0);
        match (self.depth, self.logical) {
            (0, false) => self.doc.delete_range_native(0, sp, so, ep, eo, None),
            (0, true) => self.doc.delete_range_logical_native(0, sp, so, ep, eo),
            (_, false) => self
                .doc
                .delete_range_in_cell_by_path(0, 0, &path, sp, so, ep, eo),
            (_, true) => {
                (self.doc).delete_range_in_cell_by_path_logical_native(0, 0, &path, sp, so, ep, eo)
            }
        }
        .unwrap();
    }

    fn paste(&mut self, (para, offset): (usize, usize)) {
        let path = self.path(para);
        match (self.depth, self.logical) {
            (0, false) => self.doc.paste_internal_native(0, para, offset),
            (0, true) => self.doc.paste_internal_logical_native(0, para, offset),
            (_, false) => (self.doc).paste_internal_in_cell_by_path_native(0, 0, &path, offset),
            (_, true) => {
                (self.doc).paste_internal_in_cell_by_path_logical_native(0, 0, &path, offset)
            }
        }
        .unwrap();
    }

    fn type_text(&mut self, (para, offset): (usize, usize), text: &str) {
        let path = self.path(para);
        if self.depth == 0 {
            self.doc.insert_text_native(0, para, offset, text)
        } else {
            (self.doc).insert_text_in_cell_by_path(0, 0, &path, offset, text)
        }
        .unwrap();
    }

    /// 저장하고 다시 열어 저장해도 같은지 본 뒤, 필드·문단·글자 순서를 `[`·`]`·`/` 로 적는다.
    fn saved(&self) -> String {
        let saved = self.doc.export_hwpx_native().unwrap();
        assert_eq!(serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap(), saved);
        let paragraphs: Vec<String> = field_tokens(&section_xml(&saved))
            .split(|token| token == ")P")
            .map(|tokens| {
                (tokens.iter())
                    .map(|token| match token.as_bytes()[0] {
                        b'B' => "[",
                        b'E' => "]",
                        b'"' => token.trim_matches('"'),
                        _ => "",
                    })
                    .collect::<String>()
            })
            .filter(|text| !text.is_empty())
            .collect();
        paragraphs.join("/")
    }
}

/// `[`·`]` 로 적은 필드가 든 문단들(`/` 로 나눔). 필드 번호는 열린 차례다.
fn marked(text: &str) -> String {
    let (mut next, mut open) = (0, Vec::new());
    text.split('/')
        .map(|line| {
            let mut run = String::new();
            for ch in line.chars() {
                match ch {
                    '[' => {
                        next += 1;
                        open.push(next);
                        run.push_str(&begin(next));
                    }
                    ']' => run.push_str(&end(open.pop().unwrap())),
                    ch => run.push_str(&format!("<hp:t>{ch}</hp:t>")),
                }
            }
            paragraph(&run)
        })
        .collect()
}

fn each_editor(content: &str, mut check: impl FnMut(Editor, &str)) {
    for depth in 0..3 {
        for logical in [false, true] {
            let label = format!("깊이 {depth} 논리={logical}");
            check(Editor::open(content, depth, logical), &label);
        }
    }
}

#[test]
fn c9_cut_and_paste_within_field_keeps_the_text_in_the_field() {
    for (before, cut, paste, after) in [
        // 포크의 c1_cut_and_paste_within_field_keeps_the_sequence.
        ("ZZ[12/AB]CD", ((1, 0), (1, 1)), (1, 1), "ZZ[12/BA]CD"),
        // 자른 자리에 그대로 되돌리면 원본이다.
        ("ZZ[12/AB]CD", ((1, 1), (1, 2)), (1, 1), "ZZ[12/AB]CD"),
        ("ZZ[12/AB]CD", ((1, 0), (1, 2)), (1, 0), "ZZ[12/AB]CD"),
        ("ZZ[12/AB]CD", ((0, 2), (0, 3)), (0, 2), "ZZ[12/AB]CD"),
        ("ZZ[12/AB]CD", ((0, 2), (0, 4)), (0, 2), "ZZ[12/AB]CD"),
        // 한 문단 안에서 닫히는 필드.
        ("X[ABC]Y", ((0, 3), (0, 4)), (0, 3), "X[ABC]Y"),
        ("X[ABC]Y", ((0, 1), (0, 2)), (0, 1), "X[ABC]Y"),
        ("X[ABC]Y", ((0, 1), (0, 2)), (0, 3), "X[BCA]Y"),
        // 겹친 필드는 안쪽부터 닫힌다.
        ("[A[BC]]D", ((0, 2), (0, 3)), (0, 2), "[A[BC]]D"),
        // 여러 문단 조각.
        ("X[AB/CD/EF]Y", ((0, 2), (1, 1)), (0, 2), "X[AB/CD/EF]Y"),
        ("X[AB/CD/EF]Y", ((1, 1), (2, 2)), (1, 1), "X[AB/CD/EF]Y"),
        ("X[AB/CD/EF]Y", ((0, 1), (1, 1)), (0, 1), "X[AB/CD/EF]Y"),
    ] {
        each_editor(&marked(before), |mut editor, label| {
            assert_eq!(editor.saved(), before, "{label}: 픽스처");
            editor.copy(cut);
            editor.delete(cut);
            editor.paste(paste);
            assert_eq!(
                editor.saved(),
                after,
                "{label}: {before} {cut:?} → {paste:?}"
            );
        });
    }
}

#[test]
fn c9_text_from_outside_the_field_still_lands_outside() {
    each_editor(&marked("ZZ[12/AB]CD"), |mut editor, label| {
        editor.type_text((1, 2), "X");
        assert_eq!(editor.saved(), "ZZ[12/AB]XCD", "{label}: 경계에 친 글");
    });
    each_editor(&marked("ZZ[12/AB]CD"), |mut editor, label| {
        let cut = ((1, 0), (1, 1));
        editor.copy(cut);
        editor.delete(cut);
        editor.type_text((1, 1), "X");
        assert_eq!(
            editor.saved(),
            "ZZ[12/B]XCD",
            "{label}: 자른 뒤 경계에 친 글"
        );
    });
    for (from, paste, after) in [
        // 필드 밖의 글을 경계에 붙인다.
        (((1, 2), (1, 3)), (1, 2), "ZZ[12/AB]CCD"),
        // 필드 안의 글을 필드에서 떨어진 자리에 붙인다.
        (((1, 0), (1, 1)), (1, 4), "ZZ[12/AB]CDA"),
        (((1, 0), (1, 1)), (0, 0), "AZZ[12/AB]CD"),
    ] {
        each_editor(&marked("ZZ[12/AB]CD"), |mut editor, label| {
            editor.copy(from);
            editor.paste(paste);
            assert_eq!(editor.saved(), after, "{label}: {from:?} → {paste:?}");
        });
    }
}

#[test]
fn c8_empty_fields_touching_the_selection_are_copied_whole() {
    for (source, from, expected) in [
        // 포크의 c7_empty_field_at_included_end_boundary_is_copied_whole (r7 · interior).
        ("[A][]/T", ((0, 0), (0, 1)), "[A][]/[A][]T"),
        ("[A][]B[]/T", ((0, 0), (0, 1)), "[A][]B[]/[A][]T"),
        // 시작 쪽 경계도 같은 규칙이다.
        ("[A][]B[]/T", ((0, 1), (0, 2)), "[A][]B[]/[]B[]T"),
        ("[][A]B/T", ((0, 0), (0, 1)), "[][A]B/[][A]T"),
        // 닿지 않은 빈 필드와 선택 끝에서 시작하는 필드는 빠진다.
        ("AB[]C/T", ((0, 0), (0, 1)), "AB[]C/AT"),
        ("A[B]/T", ((0, 0), (0, 1)), "A[B]/AT"),
    ] {
        each_editor(&marked(source), |mut editor, label| {
            editor.copy(from);
            editor.paste((1, 0));
            assert_eq!(editor.saved(), expected, "{label}: {source} {from:?}");
        });
    }
}

#[test]
fn c8_text_selection_ending_before_a_trailing_table_leaves_the_table() {
    // `ZZ` 문단 뒤에 표 문단을 합치면 표는 «ZZ» 바로 뒤, 글자 자리 2 에 선다.
    let table = table_with_secret_field();
    let trailing = table.replacen("<hp:tbl ", "<hp:t>ZZ</hp:t><hp:tbl ", 1);
    let content = format!("{trailing}{}", paragraph("<hp:t>DEST</hp:t>"));
    let secrets = |editor: &Editor| {
        section_xml(&editor.doc.export_hwpx_native().unwrap())
            .matches("SECRET")
            .count()
    };
    for start in [0, 1] {
        each_editor(&content, |mut editor, label| {
            assert_eq!(secrets(&editor), 1, "{label}: 픽스처");
            editor.copy(((0, start), (0, 2)));
            editor.paste((1, 0));
            assert_eq!(secrets(&editor), 1, "{label}: [{start}, 2) 가 표를 담았다");
            assert!(
                editor.saved().contains(&format!("{}DEST", &"ZZ"[start..])),
                "{label}"
            );
        });
    }
    // 오려도 표는 제자리에 남는다. 복사가 담지 않은 것을 삭제가 지우면 표가 사라진다.
    for start in [0, 1] {
        each_editor(&content, |mut editor, label| {
            let cut = ((0, start), (0, 2));
            editor.copy(cut);
            editor.delete(cut);
            assert_eq!(
                secrets(&editor),
                1,
                "{label}: [{start}, 2) 삭제가 표를 지웠다"
            );
            editor.paste((1, 0));
            assert_eq!(secrets(&editor), 1, "{label}: [{start}, 2) 오려 붙이기");
        });
    }
    each_editor(&content, |mut editor, label| {
        let cut = ((0, 0), (1, 1));
        editor.copy(cut);
        editor.delete(cut);
        assert_eq!(secrets(&editor), 0, "{label}: 문단을 지나간 삭제");
        editor.paste((0, 3));
        assert_eq!(secrets(&editor), 1, "{label}: 문단을 지나간 오려 붙이기");
    });
    // 다음 문단까지 이어진 선택과 표를 직접 고른 복사는 표를 담는다.
    each_editor(&content, |mut editor, label| {
        editor.copy(((0, 0), (1, 1)));
        editor.paste((1, 4));
        assert_eq!(secrets(&editor), 2, "{label}: 문단을 지나간 선택");
    });
    each_editor(&content, |mut editor, label| {
        let path = editor.path(0);
        editor.doc.copy_control_native(0, 0, &path, 0).unwrap();
        editor.paste((1, 4));
        assert_eq!(secrets(&editor), 2, "{label}: 표 복사");
    });

    // R1 재현 그대로 — 두 문단을 합쳐 만든 문서.
    let separate = format!(
        "{}{table}{}",
        paragraph("<hp:t>ZZ</hp:t>"),
        paragraph("<hp:t>DEST</hp:t>")
    );
    for (start, logical) in [(0, false), (1, false), (0, true), (1, true)] {
        let mut editor = Editor::open(&separate, 0, logical);
        editor.doc.merge_paragraph_native(0, 1).unwrap();
        editor.copy(((0, start), (0, 2)));
        editor.paste((1, 0));
        assert_eq!(secrets(&editor), 1, "합친 문단 [{start}, 2) 논리={logical}");
    }
}

#[test]
fn c9_partial_field_pasted_into_another_field_joins_that_field() {
    let one = |from, to| ((0, from), (0, to));
    for (before, range, cut, paste, after) in [
        // 필드의 앞·가운데·끝을 다른 필드 안에 붙인다.
        ("Z[ABC][DEF]Y", one(1, 2), false, (0, 5), "Z[ABC][DAEF]Y"),
        ("Z[ABC][DEF]Y", one(1, 2), true, (0, 4), "Z[BC][DAEF]Y"),
        ("Z[ABC][DEF]Y", one(2, 3), false, (0, 5), "Z[ABC][DBEF]Y"),
        ("Z[ABC][DEF]Y", one(3, 4), false, (0, 5), "Z[ABC][DCEF]Y"),
        // 뒤 필드에서 앞 필드로.
        ("Z[ABC][DEF]Y", one(4, 5), false, (0, 2), "Z[ADBC][DEF]Y"),
        ("Z[ABC][DEF]Y", one(4, 5), true, (0, 3), "Z[ABDC][EF]Y"),
        // 필드 밖의 글과 함께 고른 앞부분, 두 필드에 걸친 선택.
        ("Z[ABC][DEF]Y", one(0, 2), false, (0, 5), "Z[ABC][DZAEF]Y"),
        ("Z[ABC][DEF]Y", one(3, 5), false, (0, 6), "Z[ABC][DECDF]Y"),
        // 겹친 필드 안에 붙인다.
        (
            "Z[ABC][D[EF]G]Y",
            one(1, 2),
            false,
            (0, 6),
            "Z[ABC][D[EAF]G]Y",
        ),
        (
            "Z[ABC][D[EF]G]Y",
            one(5, 6),
            false,
            (0, 2),
            "Z[AEBC][D[EF]G]Y",
        ),
        // 통째로 고른 필드는 필드로 남고, 붙은 자리의 필드도 뒷글을 잃지 않는다.
        (
            "Z[ABC][DEF]Y",
            one(1, 4),
            false,
            (0, 5),
            "Z[ABC][D[ABC]EF]Y",
        ),
        // 같은 필드 안으로 돌아가는 글.
        ("Z[ABC][DEF]Y", one(1, 2), false, (0, 2), "Z[AABC][DEF]Y"),
        ("Z[ABC][DEF]Y", one(1, 2), false, (0, 3), "Z[ABAC][DEF]Y"),
        // 문단에 걸친 필드 안.
        (
            "Z[ABC]/X[DE/FG]Y",
            one(1, 2),
            false,
            (1, 2),
            "Z[ABC]/X[DAE/FG]Y",
        ),
        (
            "Z[ABC]/X[DE/FG]Y",
            one(1, 2),
            false,
            (2, 1),
            "Z[ABC]/X[DE/FAG]Y",
        ),
        (
            "Z[ABC]/X[DE/FG]Y",
            one(1, 2),
            false,
            (2, 0),
            "Z[ABC]/X[DE/AFG]Y",
        ),
        (
            "X[AB/CD]/Z[EFG]Y",
            one(1, 2),
            false,
            (2, 2),
            "X[AB/CD]/Z[EAFG]Y",
        ),
        // 여러 문단 조각.
        (
            "P/Q/Z[DEF]Y",
            ((0, 0), (1, 1)),
            false,
            (2, 2),
            "P/Q/Z[DP/QEF]Y",
        ),
        (
            "PX/[ABC]/Z[DEF]Y",
            ((0, 1), (1, 2)),
            false,
            (2, 2),
            "PX/[ABC]/Z[DX/ABEF]Y",
        ),
    ] {
        each_editor(&marked(before), |mut editor, label| {
            assert_eq!(editor.saved(), before, "{label}: 픽스처");
            editor.copy(range);
            if cut {
                editor.delete(range);
            }
            editor.paste(paste);
            assert_eq!(
                editor.saved(),
                after,
                "{label}: {before} {range:?} 자르기={cut} → {paste:?}"
            );
        });
    }
}

#[test]
fn c9_partial_field_joins_after_an_inline_object_on_the_same_line() {
    // 글자처럼 취급한 표가 앞에 있으면 논리 자리가 글자 자리보다 한 칸 뒤다.
    let table = table_with_secret_field().replacen(
        "<hp:tr>",
        r#"<hp:pos treatAsChar="1" vertRelTo="PARA" horzRelTo="PARA"/><hp:tr>"#,
        1,
    );
    let table = table.replace(&begin(1), "").replace(&end(1), "");
    let start = table.find("<hp:tbl ").unwrap();
    let end = table.rfind("</hp:tbl>").unwrap() + "</hp:tbl>".len();
    let content =
        marked("Z[ABC][DEF]Y").replacen("<hp:t>Z", &format!("{}<hp:t>Z", &table[start..end]), 1);
    for depth in 0..3 {
        let mut editor = Editor::open(&content, depth, true);
        editor.copy(((0, 2), (0, 3)));
        editor.paste((0, 6));
        let saved = editor.saved();
        assert!(saved.ends_with("Z[ABC][DAEF]Y"), "깊이 {depth}: {saved}");
    }
}

#[test]
fn c8_whole_range_takes_every_object_and_an_ordinary_range_does_not() {
    // 전체 선택만 끝을 u32::MAX 로 보낸다. 경계 삭제가 거절하던 조합도 복사한 만큼 지운다.
    const PAST_END: usize = u32::MAX as usize;
    let table = table_with_secret_field();
    let start = table.find("<hp:tbl ").unwrap();
    let object = &table[start..table.rfind("</hp:tbl>").unwrap() + "</hp:tbl>".len()];
    let inline = object.replacen(
        "<hp:tr>",
        r#"<hp:pos treatAsChar="1" vertRelTo="PARA" horzRelTo="PARA"/><hp:tr>"#,
        1,
    );
    let field = format!("{}<hp:t>F</hp:t>{}", begin(7), end(7));
    let secrets = |editor: &Editor| {
        section_xml(&editor.doc.export_hwpx_native().unwrap())
            .matches("SECRET")
            .count()
    };
    for (label, last) in [
        ("표", format!("<hp:t>ZZ</hp:t>{object}")),
        ("글자처럼 취급한 표", format!("<hp:t>ZZ</hp:t>{inline}")),
        ("표 둘", format!("<hp:t>ZZ</hp:t>{object}{object}")),
        ("필드와 표", format!("{field}<hp:t>ZZ</hp:t>{object}")),
        ("표만", object.to_string()),
    ] {
        let tables = last.matches("<hp:tbl ").count();
        for before in [
            vec![],
            vec!["<hp:t>HEAD</hp:t>"],
            vec!["<hp:t>HEAD</hp:t>", object],
        ] {
            let content: String = (before.iter().copied())
                .chain([last.as_str()])
                .map(paragraph)
                .collect();
            let tables = tables + before.len() / 2;
            let whole = ((0, 0), (before.len(), PAST_END));
            each_editor(&content, |mut editor, place| {
                let label = format!("{label} · {place} · 앞 문단 {}", before.len());
                assert_eq!(secrets(&editor), tables, "{label}: 픽스처");
                editor.logical = false;
                editor.copy(whole);
                editor.paste((0, 0));
                assert_eq!(secrets(&editor), 2 * tables, "{label}: 복사");
            });
            each_editor(&content, |mut editor, place| {
                let label = format!("{label} · {place} · 앞 문단 {}", before.len());
                editor.logical = true;
                editor.delete(whole);
                assert_eq!(secrets(&editor), 0, "{label}: 삭제");
                let saved = editor.saved();
                assert!(
                    !saved.contains("ZZ") && !saved.contains("HEAD"),
                    "{label}: {saved}"
                );
                editor.type_text((0, 0), "NEW");
                assert!(editor.saved().contains("NEW"), "{label}: 지운 뒤 입력");
            });
        }
    }
}

#[test]
fn c8_whole_range_removes_both_markers_of_every_enclosed_field() {
    const PAST_END: usize = u32::MAX as usize;
    for source in [
        "Z[ABC/DEF]Y/ZZ",
        "HEAD/Z[ABC/DEF]ZZ",
        "Z[ABC/MID/DEF]ZZ",
        "[F]ZZ",
        "[]ZZ",
        "[A[B/C]D]/[]",
        "[A]/B[C/D/E]/[F]",
    ] {
        let whole = ((0, 0), (source.matches('/').count(), PAST_END));
        each_editor(&marked(source), |mut editor, label| {
            editor.logical = false;
            editor.copy(whole);
            editor.logical = true;
            editor.delete(whole);
            // 셀 깊이만큼 바깥 문단은 남고 안쪽 표지와 글은 모두 사라진다.
            assert_eq!(editor.saved(), "", "{label}: {source} 삭제");
            editor.paste((0, 0));
            assert_eq!(editor.saved(), source, "{label}: {source} 되붙이기");
        });
    }
    // 짝이 범위 밖에 있는 표지는 남아 저장본의 짝이 맞는다.
    each_editor(&marked("Z[ABC/DEF]Y"), |mut editor, label| {
        editor.logical = true;
        editor.delete(((1, 0), (1, PAST_END)));
        assert_eq!(editor.saved(), "Z[ABC/]", "{label}: 앞 문단에서 열린 필드");
    });
}
