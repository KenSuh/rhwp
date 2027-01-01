//! 관계형 검사 — GearUp 포크의 `src/**` 단위 시험이 지키던 계약을 공개 API 로 다시 본다.
//! 주석 갱신: 2026-12-30 (KST). 원본 = GearUp 포크 `10e5ce8066` 의 `serializer/hwpx/table.rs`·
//! `model/{page,paragraph,table}`·`document_core/mod.rs` 단위 시험.
//!
//! 시각 측정 없음 — 저장 XML 의 속성 값과 문서 모델만 본다. 기대값은 아래 입력 XML 의 글자다.

use rhwp::document_core::DocumentCore;
use rhwp::model::bin_data::BinDataBytes;
use rhwp::model::control::Control;
use rhwp::model::page::{PageAreas, PageDef};
use rhwp::model::paragraph::Paragraph;
use std::io::{Cursor, Read, Write};

const SECTION: &str = "Contents/section0.xml";

/// 모든 표시가 꺼진 1행 2열 표.
const BASE_TABLE: &str = concat!(
    r#"<hp:tbl id="7" zOrder="0" numberingType="TABLE" textWrap="TOP_AND_BOTTOM" textFlow="BOTH_SIDES" lock="0" dropcapstyle="None" pageBreak="NONE" repeatHeader="1" rowCnt="1" colCnt="2" cellSpacing="0" borderFillIDRef="1" noAdjust="0">"#,
    r#"<hp:sz width="2000" widthRelTo="ABSOLUTE" height="1000" heightRelTo="ABSOLUTE" protect="0"/>"#,
    r#"<hp:pos treatAsChar="1" affectLSpacing="0" flowWithText="1" allowOverlap="0" holdAnchorAndSO="0" vertRelTo="PARA" horzRelTo="PARA" vertAlign="TOP" horzAlign="LEFT" vertOffset="0" horzOffset="0"/>"#,
    r#"<hp:outMargin left="0" right="0" top="0" bottom="0"/><hp:inMargin left="0" right="0" top="0" bottom="0"/><hp:tr>"#,
    r#"<hp:tc name="" header="0" hasMargin="0" protect="0" editable="0" dirty="0" borderFillIDRef="1"><hp:subList id="" textDirection="HORIZONTAL" lineWrap="BREAK" vertAlign="CENTER" linkListIDRef="0" linkListNextIDRef="0" textWidth="0" textHeight="0" hasTextRef="0" hasNumRef="0"><hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0"><hp:run charPrIDRef="0"><hp:t>A</hp:t></hp:run></hp:p></hp:subList><hp:cellAddr colAddr="0" rowAddr="0"/><hp:cellSpan colSpan="1" rowSpan="1"/><hp:cellSz width="1000" height="1000"/><hp:cellMargin left="0" right="0" top="0" bottom="0"/></hp:tc>"#,
    r#"<hp:tc name="" header="0" hasMargin="0" protect="0" editable="0" dirty="0" borderFillIDRef="1"><hp:subList id="" textDirection="HORIZONTAL" lineWrap="BREAK" vertAlign="CENTER" linkListIDRef="0" linkListNextIDRef="0" textWidth="0" textHeight="0" hasTextRef="0" hasNumRef="0"><hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0"><hp:run charPrIDRef="0"><hp:t>B</hp:t></hp:run></hp:p></hp:subList><hp:cellAddr colAddr="1" rowAddr="0"/><hp:cellSpan colSpan="1" rowSpan="1"/><hp:cellSz width="1000" height="1000"/><hp:cellMargin left="0" right="0" top="0" bottom="0"/></hp:tc>"#,
    r#"</hp:tr></hp:tbl>"#,
);

/// `BASE_TABLE` 의 `from` 을 `to` 로 바꾼 표 하나가 든 HWPX.
fn document_with(from: &str, to: &str) -> Vec<u8> {
    assert!(BASE_TABLE.contains(from), "기준 표에 {from} 이 없다");
    let table = BASE_TABLE.replacen(from, to, 1);
    let section = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><hs:sec xmlns:hp="http://www.hancom.co.kr/hwpml/2011/paragraph" xmlns:hs="http://www.hancom.co.kr/hwpml/2011/section"><hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0"><hp:run charPrIDRef="0">{table}</hp:run></hp:p></hs:sec>"#
    );
    let blank = include_bytes!("../../samples/hwpx/ref/ref_empty.hwpx");
    let mut source = zip::ZipArchive::new(Cursor::new(blank)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let name = entry.name().unwrap().to_string();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == SECTION {
            bytes = section.clone().into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&bytes).unwrap();
    }
    out.finish().unwrap().into_inner()
}

fn section_xml(hwpx: &[u8]) -> String {
    let mut xml = String::new();
    zip::ZipArchive::new(Cursor::new(hwpx))
        .unwrap()
        .by_name(SECTION)
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

/// `nth` 번째 `<hp:element …>` 여는 태그의 속성 값.
fn attribute(xml: &str, element: &str, nth: usize, name: &str) -> String {
    let tag = xml.split(&format!("<hp:{element} ")).nth(nth + 1).unwrap();
    let tag = format!(" {}", tag.split_once('>').unwrap().0);
    let value = tag.split_once(&format!(" {name}=\"")).unwrap().1;
    value.split_once('"').unwrap().0.to_string()
}

#[test]
fn table_and_cell_attributes_survive_two_saves() {
    // (요소, 속성, 기준 값, 입력 값). 요소의 첫 번째 것만 바꾼다.
    let cases = [
        ("tbl", "lock", "0", "1"),
        ("tbl", "textFlow", "BOTH_SIDES", "LEFT_ONLY"),
        ("tbl", "textFlow", "BOTH_SIDES", "RIGHT_ONLY"),
        ("tbl", "textFlow", "BOTH_SIDES", "LARGEST_ONLY"),
        ("tbl", "textWrap", "TOP_AND_BOTTOM", "TIGHT"),
        ("tbl", "textWrap", "TOP_AND_BOTTOM", "THROUGH"),
        ("tbl", "textWrap", "TOP_AND_BOTTOM", "SQUARE"),
        ("tbl", "textWrap", "TOP_AND_BOTTOM", "BEHIND_TEXT"),
        ("tbl", "textWrap", "TOP_AND_BOTTOM", "IN_FRONT_OF_TEXT"),
        ("tbl", "pageBreak", "NONE", "TABLE"),
        ("tbl", "pageBreak", "NONE", "CELL"),
        ("tbl", "repeatHeader", "1", "0"),
        ("tbl", "noAdjust", "0", "1"),
        ("sz", "widthRelTo", "ABSOLUTE", "PARA"),
        ("sz", "widthRelTo", "ABSOLUTE", "COLUMN"),
        ("sz", "heightRelTo", "ABSOLUTE", "PAGE"),
        ("sz", "protect", "0", "1"),
        ("pos", "allowOverlap", "0", "1"),
        ("pos", "flowWithText", "1", "0"),
        ("pos", "affectLSpacing", "0", "1"),
        ("pos", "holdAnchorAndSO", "0", "1"),
        ("tc", "protect", "0", "1"),
        ("tc", "editable", "0", "1"),
        ("tc", "dirty", "0", "1"),
        ("subList", "lineWrap", "BREAK", "SQUEEZE"),
        ("subList", "lineWrap", "BREAK", "KEEP"),
    ];
    let mut lost = Vec::new();
    for (element, name, base, value) in cases {
        let open = BASE_TABLE.find(&format!("<hp:{element} ")).unwrap();
        let tag = &BASE_TABLE[open..open + BASE_TABLE[open..].find('>').unwrap()];
        let edited = tag.replace(
            &format!(r#" {name}="{base}""#),
            &format!(r#" {name}="{value}""#),
        );
        assert_ne!(tag, edited, "{element}.{name}");
        let mut bytes = document_with(tag, &edited);
        for save in 1..=2 {
            bytes = DocumentCore::from_bytes(&bytes)
                .unwrap()
                .export_hwpx_native()
                .unwrap();
            let xml = section_xml(&bytes);
            let actual = attribute(&xml, element, 0, name);
            if actual != value {
                lost.push(format!("저장 {save}: {element}.{name}={value} → {actual}"));
            }
            // 손대지 않은 둘째 칸에는 번지지 않는다.
            if matches!(element, "tc" | "subList") {
                assert_eq!(attribute(&xml, element, 1, name), base, "{element}.{name}");
            }
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

/// 표 칸 깊이가 `depth` 인 문단 가운데 글이 있는 첫 문단.
fn first_cell_text(paragraphs: &mut [Paragraph], depth: usize) -> Option<&mut Paragraph> {
    paragraphs.iter_mut().find_map(|paragraph| {
        if depth == 0 {
            return (!paragraph.text.is_empty()).then_some(paragraph);
        }
        paragraph
            .controls
            .iter_mut()
            .filter_map(|control| match control {
                Control::Table(table) => Some(table),
                _ => None,
            })
            .flat_map(|table| table.cells.iter_mut())
            .find_map(|cell| first_cell_text(&mut cell.paragraphs, depth - 1))
    })
}

#[test]
fn reflow_on_demand_restores_lines_dropped_after_open_at_every_cell_depth() {
    // Given: 줄 정보가 온전한 한컴 저장본에서 호스트가 고른 칸의 줄만 비워 다시 넣는다
    let source = include_bytes!("../fixtures/table-fidelity/T7_nested_row_first_line_height.hwpx");
    for depth in [1, 2] {
        let mut core = DocumentCore::from_bytes(source).unwrap();
        assert_eq!(core.reflow_linesegs_on_demand(), 0, "원본은 고칠 줄이 없다");
        let mut model = core.document().clone();
        first_cell_text(&mut model.sections[0].paragraphs, depth)
            .expect("글이 있는 칸")
            .line_segs
            .clear();
        core.set_document(model);
        // When: 명시적으로 줄을 다시 나눈다
        let reflowed = core.reflow_linesegs_on_demand();
        // Then: 비운 문단 하나만 높이 있는 줄을 되찾는다
        assert_eq!(reflowed, 1, "깊이 {depth}: 다시 나눈 문단 수");
        let mut model = core.document().clone();
        let paragraph = first_cell_text(&mut model.sections[0].paragraphs, depth).unwrap();
        assert!(
            paragraph
                .line_segs
                .first()
                .is_some_and(|line| line.line_height > 0),
            "깊이 {depth}: 줄이 되살아나지 않았다"
        );
    }
}

#[test]
fn reflow_on_demand_looks_at_the_current_document_not_the_opened_one() {
    // Given: 열 때 경고가 하나도 없던 문서
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native().unwrap();
    core.insert_text_native(0, 0, 0, "본문 글").unwrap();
    assert!(core.validation_report().is_empty());
    let mut model = core.document().clone();
    model.sections[0].paragraphs[0].line_segs.clear();
    core.set_document(model);
    // When · Then: 그 뒤 비운 줄도 찾아 다시 나눈다
    assert_eq!(core.reflow_linesegs_on_demand(), 1);
    assert!(core.document().sections[0].paragraphs[0].line_segs[0].line_height > 0);
}

#[test]
fn inserted_row_keeps_the_template_line_wrap() {
    let all_squeeze = BASE_TABLE.replace(r#"lineWrap="BREAK""#, r#"lineWrap="SQUEEZE""#);
    let mut core = DocumentCore::from_bytes(&document_with(BASE_TABLE, &all_squeeze)).unwrap();
    core.insert_table_row_native(0, 0, 0, 0, true).unwrap();
    let xml = section_xml(&core.export_hwpx_native().unwrap());
    for cell in 0..4 {
        assert_eq!(attribute(&xml, "subList", cell, "lineWrap"), "SQUEEZE");
    }
}

#[test]
fn zero_size_section_with_margins_keeps_a_usable_body_area() {
    // 실제 공고(대중소상생형 참가신청서)의 빈 꼬리 구역이 0×0 에 여백만 가진 채 들어온다.
    // 포크는 언더플로 패닉을 0 으로 막았고, v0.9.3 은 용지를 A4 로 되돌려 본문을 남긴다.
    let areas = PageAreas::from_page_def(&PageDef {
        margin_left: 4252,
        margin_right: 4252,
        margin_top: 5669,
        margin_bottom: 4252,
        margin_header: 2835,
        margin_footer: 2835,
        ..Default::default()
    });
    assert!(areas.body_area.right > areas.body_area.left);
    assert!(areas.body_area.bottom > areas.body_area.top);
}

#[test]
fn char_shape_range_applies_to_a_paragraph_without_shape_refs() {
    // 새 표 셀처럼 글자모양 목록이 비어 있어도 고른 글자에만 서식이 걸린다.
    let mut para = Paragraph::default();
    para.insert_text_at(0, "ABCDE");
    para.char_shapes.clear();
    para.apply_char_shape_range(1, 4, 99);
    let runs: Vec<_> = para
        .char_shapes
        .iter()
        .map(|shape| (shape.start_pos, shape.char_shape_id))
        .collect();
    assert_eq!(runs, [(0, 0), (1, 99), (4, 0)]);
}

#[test]
fn undo_snapshots_do_not_copy_image_bytes() {
    // 되돌리기 스냅샷은 문서를 통째로 복제한다. 그림 바이트가 소유 `Vec` 이면 그림이 많은 문서에서
    // 스냅샷마다 전부 복사돼 WASM 4 GiB 한계에 닿는다. 공유 리졸버여야 복제가 포인터 하나로 끝난다.
    let mut core =
        DocumentCore::from_bytes(include_bytes!("../../samples/tac-img-02.hwpx")).unwrap();
    core.save_snapshot_native();
    let images = &core.document().bin_data_content;
    assert!(!images.is_empty());
    for image in images {
        assert!(
            matches!(image.data, BinDataBytes::Lazy { .. }),
            "그림 {} 의 바이트가 스냅샷마다 복사된다",
            image.id
        );
    }
}

/// 쪽 끝에 걸린 새 표는 다시 연 문서와 같은 쪽 수를 가진다.
///
/// 문서 작성기는 표를 만든 직후의 쪽 수와 저장본을 다시 연 쪽 수가 같아야 저장을 받아들인다.
/// 표를 다음 쪽으로 넘기면서 앞쪽에서 쓴 높이를 들고 가면 둘째 행이 빈자리가 넉넉한데도 셋째 쪽으로
/// 밀린다. 첫 문단의 아래 간격을 조금씩 키워 쪽 끝에 남는 높이를 한 줄 폭 안에서 훑는다.
#[test]
fn new_table_at_a_page_end_paginates_like_the_reopened_document() {
    let mut split_differs = Vec::new();
    for line_count in 38..=42 {
        for spacing in (0..3200).step_by(400) {
            let mut core = DocumentCore::new_empty();
            core.create_blank_document_native().expect("빈 문서");
            for line in 0..line_count {
                core.insert_text_native(0, line, 0, "앞줄")
                    .expect("앞줄 입력");
                // 표 바로 앞 제목만 12pt 다. 새 칸은 그 글자 크기로 만들어지고, 아래에서 9pt 로 줄면
                // 표의 선언 높이가 실제 행 높이보다 크게 남는다.
                if line + 1 == line_count {
                    core.apply_char_format_native(0, line, 0, 2, r#"{"fontSize":1200}"#)
                        .expect("제목 글자 크기");
                }
                core.split_paragraph_native(0, line, 2, None)
                    .expect("앞줄 나누기");
            }
            core.apply_para_format_native(0, 0, &format!(r#"{{"spacingAfter":{spacing}}}"#))
                .expect("첫 문단 아래 간격");
            core.create_table_ex_native(0, line_count, 0, 2, 1, false, Some(&[40_000]), None)
                .expect("표 만들기");
            let table_para = core.document().sections[0]
                .paragraphs
                .iter()
                .position(|para| matches!(para.controls.first(), Some(Control::Table(_))))
                .expect("표 문단");
            core.set_table_properties_native(0, table_para, 0, r#"{"pageBreak":2}"#)
                .expect("행 단위 쪽 나눔");
            for cell in 0..2 {
                core.insert_text_in_cell_native(0, table_para, 0, cell, 0, 0, "칸")
                    .expect("칸 입력");
                core.apply_char_format_in_cell_native(
                    0,
                    table_para,
                    0,
                    cell,
                    0,
                    0,
                    1,
                    r#"{"fontSize":900}"#,
                )
                .expect("칸 글자 크기");
            }
            let before = core.page_count();
            let saved = core.export_hwp_native().expect("HWP 저장");
            let after = DocumentCore::from_bytes(&saved)
                .expect("다시 열기")
                .page_count();
            if before != after {
                split_differs.push((line_count, spacing, before, after));
            }
        }
    }
    assert!(
        split_differs.is_empty(),
        "(앞줄 수, 아래 간격, 저장 전 쪽 수, 다시 연 쪽 수) {split_differs:?}"
    );
}
