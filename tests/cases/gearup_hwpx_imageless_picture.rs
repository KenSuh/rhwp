//! 관계형 검사 — GearUp 포크 회귀 계약을 v0.9.3 공개 API 로 옮겼다.
//! 주석 갱신: 2026-12-30 21:11 KST. 원본 = GearUp 포크 `10e5ce8066` 의 `tests/hwpx_imageless_picture.rs`.
//!
//! Visual Sweep 측정 안 함 — 독립 한컴 Print PDF 와의 일치율 근거로 쓰지 않는다.
//!
//! 그림 없는 그림 개체(`<hc:img binaryItemIDRef="">`)의 저장→재열기 왕복과 미등록 그림 참조 거부를 검증한다.
//!
//! 한컴은 그림을 지운 그림 개체를 빈 참조로 저장한다(T5 결재 양식의 두 번째 `<hp:pic>`). rhwp 는 이것을
//! bin_data_id 0 으로 읽고 같은 빈 참조로 쓴다. 참조가 비어 있지 않은데 풀리지 않거나 참조 자체가 없으면
//! 저장을 거부한다. 거부는 그림이 표·중첩 표·캡션·묶음 어디에 있든 같다.

use quick_xml::events::Event;
use quick_xml::Reader;
use rhwp::model::control::Control;
use rhwp::parser::hwpx::parse_hwpx;
use rhwp::serializer::hwpx::serialize_hwpx;

const T5: &[u8] = include_bytes!("../fixtures/table-fidelity/T5_36395325_gyeoljae_consulting.hwpx");

fn fixture(body: &str) -> Vec<u8> {
    fixture_with_images(body, &[])
}

/// `images` 는 매니페스트에 올리고 데이터도 넣을 그림의 (항목 id, 바이트).
fn fixture_with_images(body: &str, images: &[(&str, &[u8])]) -> Vec<u8> {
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
        if name == "Contents/content.hpf" {
            let items: String = (images.iter())
                .map(|(id, _)| {
                    format!(
                        r#"<opf:item id="{id}" href="BinData/{id}.png" media-type="image/png" isEmbeded="1"/>"#
                    )
                })
                .collect();
            bytes = String::from_utf8(bytes)
                .unwrap()
                .replace("</opf:manifest>", &format!("{items}</opf:manifest>"))
                .into_bytes();
        }
        output
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    for (id, bytes) in images {
        output
            .start_file(
                format!("BinData/{id}.png"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        output.write_all(bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn zip_entry(hwpx: &[u8], name: &str) -> Option<String> {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(hwpx)).unwrap();
    let mut entry = archive.by_name(name).ok()?;
    let mut s = String::new();
    entry.read_to_string(&mut s).unwrap();
    Some(s)
}

fn zip_names(hwpx: &[u8]) -> Vec<String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(hwpx)).unwrap();
    let mut names: Vec<String> = (0..archive.len())
        .map(|i| archive.by_index(i).unwrap().name().unwrap().to_string())
        .collect();
    names.sort();
    names
}

/// `<hc:img>` 의 binaryItemIDRef 값을 문서 순서로 모은다.
fn img_refs(section_xml: &str) -> Vec<String> {
    let mut reader = Reader::from_str(section_xml);
    let mut out = Vec::new();
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf).unwrap() {
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == "img" => {
                for a in e.attributes().flatten() {
                    if a.key.as_ref() == "binaryItemIDRef" {
                        out.push(a.value.to_string());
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

fn picture(reference: &str) -> String {
    format!(
        r#"<hp:p paraPrIDRef="0" styleIDRef="0"><hp:run charPrIDRef="0"><hp:pic id="7" zOrder="5" numberingType="PICTURE" textWrap="TOP_AND_BOTTOM" textFlow="BOTH_SIDES" lock="0" dropcapstyle="None" href="" groupLevel="0" instid="8" reverse="0"><hp:offset x="0" y="0"/><hp:orgSz width="124125" height="77775"/><hp:curSz width="8443" height="4212"/><hp:flip horizontal="0" vertical="0"/><hp:rotationInfo angle="0" centerX="4221" centerY="2106" rotateimage="1"/><hp:renderingInfo><hc:transMatrix e1="1" e2="0" e3="0" e4="0" e5="1" e6="0"/><hc:scaMatrix e1="0.06802" e2="0" e3="0" e4="0" e5="0.054156" e6="0"/><hc:rotMatrix e1="1" e2="0" e3="0" e4="0" e5="1" e6="0"/></hp:renderingInfo><hp:imgRect><hc:pt0 x="0" y="0"/><hc:pt1 x="124125" y="0"/><hc:pt2 x="124125" y="77775"/><hc:pt3 x="0" y="77775"/></hp:imgRect><hp:imgClip left="0" right="76800" top="0" bottom="48060"/><hp:inMargin left="0" right="0" top="0" bottom="0"/><hp:imgDim dimwidth="76800" dimheight="48060"/><hc:img binaryItemIDRef="{reference}" bright="0" contrast="0" effect="REAL_PIC" alpha="0"/><hp:effects/><hp:sz width="8443" widthRelTo="ABSOLUTE" height="4212" heightRelTo="ABSOLUTE" protect="0"/><hp:pos treatAsChar="1" affectLSpacing="0" flowWithText="1" allowOverlap="0" holdAnchorAndSO="0" vertRelTo="PARA" horzRelTo="PARA" vertAlign="TOP" horzAlign="LEFT" vertOffset="0" horzOffset="0"/><hp:outMargin left="0" right="0" top="0" bottom="0"/></hp:pic><hp:t>뒤</hp:t></hp:run></hp:p>"#
    )
}

fn picture_bin_ids(doc: &rhwp::model::document::Document) -> Vec<u16> {
    fn walk(paras: &[rhwp::model::paragraph::Paragraph], out: &mut Vec<u16>) {
        for p in paras {
            for c in &p.controls {
                match c {
                    Control::Picture(pic) => out.push(pic.image_attr.bin_data_id),
                    Control::Table(t) => t.cells.iter().for_each(|c| walk(&c.paragraphs, out)),
                    _ => {}
                }
            }
        }
    }
    let mut out = Vec::new();
    for s in &doc.sections {
        walk(&s.paragraphs, &mut out);
    }
    out
}

#[test]
fn imageless_picture_round_trips_with_empty_reference_two_saves() {
    let input = fixture(&picture(""));
    let doc = parse_hwpx(&input).expect("image-less picture opens");
    assert_eq!(picture_bin_ids(&doc), vec![0]);
    assert!(doc.bin_data_content.is_empty());

    let saved = serialize_hwpx(&doc).expect("image-less picture must save");
    let section = zip_entry(&saved, "Contents/section0.xml").unwrap();
    // 같은 빈 참조를 쓰고, bin 항목을 새로 만들거나 다른 그림으로 가리키지 않는다.
    assert_eq!(img_refs(&section), vec![String::new()]);
    assert!(!zip_names(&saved).iter().any(|n| n.starts_with("BinData/")));
    assert!(!zip_entry(&saved, "Contents/content.hpf")
        .unwrap()
        .contains("BinData/"));

    let reopened = parse_hwpx(&saved).expect("reopen");
    assert_eq!(picture_bin_ids(&reopened), vec![0]);
    let saved2 = serialize_hwpx(&reopened).expect("second save");
    assert_eq!(
        zip_entry(&saved2, "Contents/section0.xml").unwrap(),
        section,
        "second save must be byte-identical"
    );
}

#[test]
fn non_empty_unregistered_picture_reference_is_still_refused() {
    // 데이터가 없는 그림을 조용히 빼고 저장하지 않는다. 본문 그림과 묶음 안 그림이 같다.
    let body = picture("image7");
    let start = body.find("<hp:pic").unwrap();
    let end = body.find("</hp:pic>").unwrap() + "</hp:pic>".len();
    let grouped = format!(
        r#"{}<hp:container id="9" groupLevel="0"><hp:orgSz width="3000" height="2000"/><hp:curSz width="3000" height="2000"/>{}<hp:sz width="3000" height="2000"/></hp:container>{}"#,
        &body[..start],
        &body[start..end],
        &body[end..]
    );
    for (label, body) in [("본문", body), ("묶음", grouped)] {
        let doc = parse_hwpx(&fixture(&body)).expect("opens");
        let err = serialize_hwpx(&doc)
            .err()
            .unwrap_or_else(|| panic!("{label}: unregistered reference must be refused"));
        assert!(
            err.to_string().contains("binaryItemIDRef 미등록"),
            "{label}: {err}"
        );
    }
}

fn save_error(label: &str, input: &[u8]) -> String {
    let doc = parse_hwpx(input).unwrap_or_else(|e| panic!("{label}: 열기 {e}"));
    let internal = serialize_hwpx(&doc)
        .err()
        .unwrap_or_else(|| panic!("{label}: 풀리지 않는 그림 참조는 저장을 거부해야 한다"))
        .to_string();
    // `exportHwpx()` 가 부르는 경로도 같은 오류를 내야 한다.
    let public = rhwp::DocumentCore::from_bytes(input)
        .unwrap()
        .export_hwpx_native()
        .err()
        .unwrap_or_else(|| panic!("{label}: exportHwpx 가 그림을 잃고 저장했다"))
        .to_string();
    assert!(public.contains("binaryItemIDRef"), "{label}: {public}");
    internal
}

#[test]
fn unresolved_and_absent_references_are_refused_instead_of_becoming_empty() {
    // 참조 상태마다 뜻이 다르다. 빈 참조만 «그림 없음» 이고, 나머지를 빈 참조로 쓰면 원본의 뜻을 잃는다.
    for reference in [
        "foo",
        "image0",
        "image07",
        "image",
        "7",
        "image99999",
        "Image1",
    ] {
        let error = save_error(reference, &fixture(&picture(reference)));
        assert!(error.contains("미등록"), "{reference}: {error}");
        assert!(error.contains(reference), "{reference}: {error}");
    }
    let without_attribute = picture("").replace(r#" binaryItemIDRef="""#, "");
    let without_element = picture("").replace(
        r#"<hc:img binaryItemIDRef="" bright="0" contrast="0" effect="REAL_PIC" alpha="0"/>"#,
        "",
    );
    for (label, body) in [
        ("속성 없음", without_attribute),
        ("요소 없음", without_element),
    ] {
        assert_ne!(body, picture(""), "{label}: 픽스처가 바뀌지 않았다");
        let error = save_error(label, &fixture(&body));
        assert!(error.contains("누락"), "{label}: {error}");
    }
}

#[test]
fn an_unregistered_name_never_borrows_a_registered_picture() {
    // 매니페스트의 «logo» 는 첫 그림이라 안에서 image1 로 센다. 문서가 적은 «image1» 은 매니페스트에 없다.
    let images: [(&str, &[u8]); 1] = [("logo", PNG)];
    let good = fixture_with_images(&picture("logo"), &images);
    let saved = serialize_hwpx(&parse_hwpx(&good).unwrap()).expect("등록된 그림은 저장된다");
    assert_eq!(picture_bin_ids(&parse_hwpx(&saved).unwrap()), vec![1]);

    let error = save_error("image1", &fixture_with_images(&picture("image1"), &images));
    assert!(error.contains("미등록"), "{error}");
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89\0\0\0\nIDATx\x9cc\0\x01\0\0\x05\0\x01\r\n-\xb4\0\0\0\0IEND\xaeB`\x82";

fn text_paragraph(text: &str) -> String {
    format!(
        r#"<hp:p paraPrIDRef="0" styleIDRef="0"><hp:run charPrIDRef="0"><hp:t>{text}</hp:t></hp:run></hp:p>"#
    )
}

/// `content` 문단들을 담은 개체 하나짜리 문단.
fn container(kind: &str, content: &str) -> String {
    let sublist = |inner: &str| format!("<hp:subList>{inner}</hp:subList>");
    let cell = |inner: &str| {
        format!(
            r#"<hp:tr><hp:tc borderFillIDRef="1">{}<hp:cellAddr colAddr="0" rowAddr="0"/><hp:cellSpan colSpan="1" rowSpan="1"/><hp:cellSz width="9000" height="1000"/></hp:tc></hp:tr>"#,
            sublist(inner)
        )
    };
    let caption = format!(
        r#"<hp:caption side="BOTTOM" fullSz="0" width="8504" gap="850" lastWidth="0">{}</hp:caption>"#,
        sublist(content)
    );
    let object = match kind {
        "셀" => format!(
            r#"<hp:tbl rowCnt="1" colCnt="1" borderFillIDRef="1">{}</hp:tbl>"#,
            cell(content)
        ),
        "표 캡션" => format!(
            r#"<hp:tbl rowCnt="1" colCnt="1" borderFillIDRef="1">{caption}{}</hp:tbl>"#,
            cell(&text_paragraph("칸"))
        ),
        "글상자" => format!(
            "<hp:rect><hp:drawText>{}</hp:drawText></hp:rect>",
            sublist(content)
        ),
        "도형 캡션" => format!("<hp:rect>{caption}</hp:rect>"),
        "각주" => format!(
            "<hp:ctrl><hp:footNote>{}</hp:footNote></hp:ctrl>",
            sublist(content)
        ),
        "머리말" => format!(
            r#"<hp:ctrl><hp:header id="1" applyPageType="BOTH">{}</hp:header></hp:ctrl>"#,
            sublist(content)
        ),
        other => panic!("모르는 컨테이너 {other}"),
    };
    format!(
        r#"<hp:p paraPrIDRef="0" styleIDRef="0"><hp:run charPrIDRef="0">{object}</hp:run></hp:p>"#
    )
}

#[test]
fn missing_picture_data_stops_the_save_inside_every_container() {
    // 안쪽 오류를 컨테이너가 삼키면 표나 도형이 통째로 빠진 파일이 «저장됨» 으로 나간다.
    let containers: [&[&str]; 11] = [
        &[],
        &["셀"],
        &["셀", "셀"],
        &["표 캡션"],
        &["셀", "표 캡션"],
        &["표 캡션", "셀"],
        &["글상자"],
        &["셀", "글상자"],
        &["도형 캡션"],
        &["각주"],
        &["머리말"],
    ];
    for path in containers {
        let label = path.join(" > ");
        let wrap = |reference: &str| {
            let inner = format!("{}{}", text_paragraph("SIBLING"), picture(reference));
            let nested = (path.iter().rev()).fold(inner, |inner, kind| container(kind, &inner));
            format!(
                "{}{nested}{}",
                text_paragraph("BEFORE"),
                text_paragraph("AFTER")
            )
        };
        let images: [(&str, &[u8]); 1] = [("image1", PNG)];
        let error = save_error(&label, &fixture_with_images(&wrap("image7"), &images));
        assert!(error.contains("미등록"), "{label}: {error}");

        // 같은 자리의 정상 그림은 곁의 글·그림과 함께 남는다.
        let saved = serialize_hwpx(
            &parse_hwpx(&fixture_with_images(&wrap("image1"), &images)).expect("열기"),
        )
        .unwrap_or_else(|e| panic!("{label}: 정상 그림 저장 {e}"));
        let xml = zip_entry(&saved, "Contents/section0.xml").unwrap();
        assert_eq!(img_refs(&xml), ["image1"], "{label}");
        for text in ["BEFORE", "SIBLING", "AFTER"] {
            assert_eq!(xml.matches(text).count(), 1, "{label}: {text}");
        }
    }
}

#[test]
fn raw_t5_saves_and_keeps_its_image_and_imageless_pictures() {
    let original = img_refs(&zip_entry(T5, "Contents/section0.xml").unwrap());
    assert_eq!(original, vec!["image1".to_string(), String::new()]);

    let doc = parse_hwpx(T5).expect("T5 open");
    let saved = serialize_hwpx(&doc).expect("raw T5 must save");
    assert_eq!(
        img_refs(&zip_entry(&saved, "Contents/section0.xml").unwrap()),
        original
    );

    let core = rhwp::DocumentCore::from_bytes(T5).expect("T5 opens through DocumentCore");
    let exported = core.export_hwpx_native().expect("raw T5 must export");
    let reopened = parse_hwpx(&exported).expect("exported T5 reopens");
    assert_eq!(picture_bin_ids(&reopened), picture_bin_ids(&doc));
}

/// 첫 문단에 앞의 그림과 무관한 그림을 넣는다.
fn insert_unrelated(core: &mut rhwp::DocumentCore, para: usize) {
    core.insert_picture_native(0, para, 0, &[], PNG, 100, 100, 1, 1, "png", "", None, None)
        .unwrap();
}

#[test]
fn inserting_an_unrelated_picture_never_resolves_a_dangling_reference() {
    // 풀리지 않은 이름이 나중에 받을 순번과 같아도, 그 그림을 지정하거나 지울 때까지 저장을 거부한다.
    let cases: [(&str, &[&str]); 5] = [
        ("image1", &[]),
        ("image2", &["image1"]),
        ("image2", &["logo"]),
        ("image3", &["image1"]),
        ("foo1", &[]),
    ];
    for (dangling, registered) in cases {
        for path in [&[][..], &["셀"], &["셀", "셀"], &["표 캡션"], &["글상자"]] {
            for quote in ['"', '\''] {
                let label = format!("{registered:?} + {dangling} · {path:?} · {quote}");
                let lost = picture(dangling).replace(
                    &format!("binaryItemIDRef=\"{dangling}\""),
                    &format!("binaryItemIDRef = {quote}{dangling}{quote}"),
                );
                let lost = (path.iter().rev()).fold(lost, |inner, kind| container(kind, &inner));
                let good: String = registered.iter().map(|id| picture(id)).collect();
                let images: Vec<(&str, &[u8])> = registered.iter().map(|id| (*id, PNG)).collect();
                let body = format!("{lost}{good}{}", text_paragraph("OTHER"));
                let input = fixture_with_images(&body, &images);
                save_error(&label, &input);

                let mut core = rhwp::DocumentCore::from_bytes(&input).unwrap();
                for _ in 0..3 {
                    insert_unrelated(&mut core, 1 + registered.len());
                    let error = core
                        .export_hwpx_native()
                        .err()
                        .unwrap_or_else(|| panic!("{label}: 다른 그림을 빌려 저장했다"))
                        .to_string();
                    assert!(error.contains(dangling), "{label}: {error}");
                }
                if path.is_empty() {
                    core.delete_picture_control_native(0, 0, 0).unwrap();
                    let saved = core
                        .export_hwpx_native()
                        .expect("그 그림을 지우면 저장된다");
                    let xml = zip_entry(&saved, "Contents/section0.xml").unwrap();
                    assert_eq!(img_refs(&xml).len(), 3 + registered.len(), "{label}");
                }
            }
        }
    }
}

/// 항목 하나를 고친 HWPX.
fn with_entry(hwpx: &[u8], name: &str, edit: impl Fn(String) -> String) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    let mut original = zip::ZipArchive::new(Cursor::new(hwpx)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..original.len() {
        let mut entry = original.by_index(i).unwrap();
        let path = entry.name().unwrap().to_string();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if path == name {
            bytes = edit(String::from_utf8(bytes).unwrap()).into_bytes();
        }
        output
            .start_file(path, zip::write::SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn dangling_fill_ole_and_bullet_references_never_borrow_an_inserted_picture() {
    let brush = r#"<hc:fillBrush><hc:imgBrush mode="TILE"><hc:img binaryItemIDRef="image1" bright="0" contrast="0" effect="REAL_PIC" alpha="0"/></hc:imgBrush></hc:fillBrush>"#;
    let object =
        |inner: &str| text_paragraph("").replace("<hp:t></hp:t>", inner) + &text_paragraph("OTHER");
    let sized = r#"<hp:sz width="3000" height="2000"/>"#;
    let text = r#"<hp:t>binaryItemIDRef="image1" &lt;img binaryItemIDRef='image1'</hp:t>"#;
    let header = |extra: &str, list: &str| {
        let extra = extra.to_string();
        let close = format!("</hh:{list}>");
        with_entry(
            &fixture(&text_paragraph("OTHER")),
            "Contents/header.xml",
            move |xml| {
                assert!(xml.contains("<hh:borderFills"), "픽스처 머리글");
                if xml.contains(&close) {
                    xml.replace(&close, &format!("{extra}{close}"))
                } else {
                    let added = format!("<hh:{list} itemCnt=\"1\">{extra}{close}</hh:refList>");
                    xml.replace("</hh:refList>", &added)
                }
            },
        )
    };
    for (label, input) in [
        (
            "도형 채우기",
            fixture(&object(&format!("<hp:rect>{brush}{sized}</hp:rect>"))),
        ),
        (
            "OLE",
            fixture(&object(&format!(
                r#"<hp:ole id="1" binaryItemIDRef="image1">{sized}</hp:ole>"#
            ))),
        ),
        ("본문 글자", fixture(&object(text))),
        (
            "테두리/배경",
            header(
                &format!(r#"<hh:borderFill id="99" threeD="0" shadow="0">{brush}</hh:borderFill>"#),
                "borderFills",
            ),
        ),
        (
            "글머리표",
            header(
                r#"<hh:bullet id="1" char="□" useImage="1"><hh:paraHead level="0"/><hc:img binaryItemIDRef="image1" bright="0" contrast="0" effect="REAL_PIC" alpha="0"/></hh:bullet>"#,
                "bullets",
            ),
        ),
    ] {
        let mut core = rhwp::DocumentCore::from_bytes(&input).unwrap();
        let para = usize::from(!matches!(label, "테두리/배경" | "글머리표"));
        insert_unrelated(&mut core, para);
        let saved = core
            .export_hwpx_native()
            .unwrap_or_else(|e| panic!("{label}: {e}"));
        let bound = |hwpx: &[u8]| -> usize {
            ["Contents/section0.xml", "Contents/header.xml"]
                .iter()
                .map(|name| {
                    zip_entry(hwpx, name)
                        .unwrap()
                        .matches(" binaryItemIDRef=\"image1\"")
                        .count()
                })
                .sum()
        };
        assert_eq!(
            bound(&saved),
            1,
            "{label}: 넣은 그림 하나만 image1 을 가리킨다"
        );
        let again = serialize_hwpx(&parse_hwpx(&saved).unwrap()).unwrap();
        assert_eq!(bound(&again), 1, "{label}: 다시 저장");
        if label == "본문 글자" {
            assert_eq!(
                parse_hwpx(&again).unwrap().sections[0].paragraphs[0].text,
                r#"binaryItemIDRef="image1" <img binaryItemIDRef='image1'"#,
                "글자는 그대로다"
            );
        }
    }
}
