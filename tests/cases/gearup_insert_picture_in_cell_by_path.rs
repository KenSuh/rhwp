//! 관계형 검사 — GearUp 전용 `insertPictureInCellByPath` 의 공개 API 계약.
//! 주석 갱신: 2026-12-30 (KST). 렌더 배치 기대값을 두지 않으므로 시각 측정 대상이 아니다.
//!
//! GearUp 렌더러(`ap-composer-render`)와 임베드 명령은 셀 경로로 **글자처럼 취급되는** 그림을 넣는다.
//! upstream 의 `insertPictureInCell` 은 어울림(떠 있는) 그림이라 대신 쓸 수 없다. 기대값은 문서 모델의
//! 소유 관계(그림이 그 셀 문단에 있는가)·원본 비율·셀 안쪽 폭에서 온다.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::model::control::Control;
use rhwp::model::image::Picture;
use rhwp::model::paragraph::Paragraph;
use rhwp::model::table::Cell;
use rhwp::wasm_api::HwpDocument;

const PNG_1X1: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0a, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0d, 0x0a, 0x2d, 0xb4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae,
    0x42, 0x60, 0x82,
];

fn json_usize(json: &str, key: &str) -> usize {
    serde_json::from_str::<serde_json::Value>(json).expect("JSON")[key]
        .as_u64()
        .unwrap_or_else(|| panic!("{key} 가 없다: {json}")) as usize
}

fn path_json(path: &[(usize, usize, usize)]) -> String {
    let entries: Vec<String> = path
        .iter()
        .map(|(control, cell, para)| {
            format!("{{\"controlIndex\":{control},\"cellIndex\":{cell},\"cellParaIndex\":{para}}}")
        })
        .collect();
    format!("[{}]", entries.join(","))
}

/// 본문 표 1×1 을 만들고 (문서, 표 문단, 표 컨트롤) 을 돌려준다.
fn doc_with_table() -> (HwpDocument, usize, usize) {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().expect("빈 문서");
    let created = doc.create_table_native(0, 0, 0, 1, 1).expect("표");
    let para = json_usize(&created, "paraIdx");
    let control = json_usize(&created, "controlIdx");
    (doc, para, control)
}

fn cell_at<'a>(host: &'a Paragraph, path: &[(usize, usize, usize)]) -> &'a Cell {
    let (control, cell, para) = path[0];
    let Control::Table(table) = &host.controls[control] else {
        panic!("표가 아니다");
    };
    let cell = &table.cells[cell];
    if path.len() == 1 {
        cell
    } else {
        cell_at(&cell.paragraphs[para], &path[1..])
    }
}

fn pictures(para: &Paragraph) -> Vec<&Picture> {
    para.controls
        .iter()
        .filter_map(|control| match control {
            Control::Picture(picture) => Some(picture.as_ref()),
            _ => None,
        })
        .collect()
}

#[test]
fn nested_cell_picture_is_inline_and_owned_by_the_cell_paragraph() {
    let (mut doc, para, outer) = doc_with_table();
    let nested = doc
        .create_table_in_cell_by_path_native(0, para, &[(outer, 0, 0)], 0, 1, 1, None, None, true)
        .expect("중첩 표");
    let path = [(outer, 0, 0), (json_usize(&nested, "controlIdx"), 0, 0)];

    let inserted = doc
        .insert_picture_in_cell_by_path(
            0,
            para as u32,
            &path_json(&path),
            0,
            PNG_1X1,
            2200,
            1300,
            1,
            1,
            "png",
            "중첩 셀 그림",
        )
        .expect("삽입");
    assert_eq!(json_usize(&inserted, "paraIdx"), 0, "{inserted}");
    assert_eq!(json_usize(&inserted, "charOffset"), 1, "{inserted}");
    let control = json_usize(&inserted, "controlIdx");

    let host = &doc.document().sections[0].paragraphs[para];
    assert!(pictures(host).is_empty(), "바깥 문단에 그림이 새면 안 된다");
    let target = &cell_at(host, &path).paragraphs[0];
    let Control::Picture(picture) = &target.controls[control] else {
        panic!("controlIdx 가 그림을 가리키지 않는다");
    };
    assert!(picture.common.treat_as_char, "글자처럼 취급이어야 한다");
    assert_eq!((picture.common.width, picture.common.height), (2200, 1300));
    assert_eq!(picture.common.description, "중첩 셀 그림");
    let line = target.line_segs.first().expect("줄 정보");
    assert!(
        line.line_height >= 1300,
        "그림이 놓인 줄은 그림 높이를 담아야 한다: {}",
        line.line_height
    );
}

#[test]
fn picture_wider_than_the_cell_shrinks_with_its_aspect_ratio() {
    let (mut doc, para, control) = doc_with_table();
    let path = [(control, 0, 0)];
    doc.insert_picture_in_cell_by_path(
        0,
        para as u32,
        &path_json(&path),
        0,
        PNG_1X1,
        200_000,
        100_000,
        2,
        1,
        "png",
        "넓은 그림",
    )
    .expect("삽입");

    let cell = cell_at(&doc.document().sections[0].paragraphs[para], &path);
    let picture = pictures(&cell.paragraphs[0])[0];
    let inner = cell.width as i64 - cell.padding.left as i64 - cell.padding.right as i64;
    assert!((picture.common.width as i64) < inner, "셀 안쪽 폭을 넘는다");
    let expected_height = picture.common.width as i64 / 2;
    assert!(
        (picture.common.height as i64 - expected_height).abs() <= 1,
        "비율 2:1 이 깨졌다: {}x{}",
        picture.common.width,
        picture.common.height
    );
}

#[test]
fn picture_between_text_keeps_order_and_survives_hwpx_round_trip() {
    let (mut doc, para, control) = doc_with_table();
    let path = [(control, 0, 0)];
    doc.insert_text_in_cell_native(0, para, control, 0, 0, 0, "가나다라")
        .expect("셀 글자");
    let inserted = doc
        .insert_picture_in_cell_by_path(
            0,
            para as u32,
            &path_json(&path),
            2,
            PNG_1X1,
            1500,
            1500,
            1,
            1,
            "png",
            "도장",
        )
        .expect("삽입");
    assert_eq!(json_usize(&inserted, "charOffset"), 3);

    let saved = doc.export_hwpx_native().expect("HWPX 저장");
    let reopened = HwpDocument::from_bytes(&saved).expect("다시 열기");
    let cell = cell_at(&reopened.document().sections[0].paragraphs[para], &path);
    let target = &cell.paragraphs[0];
    assert_eq!(target.text, "가나다라");
    let kept = pictures(target);
    assert_eq!(kept.len(), 1);
    assert!(kept[0].common.treat_as_char);
    assert_eq!(
        target.control_text_positions(),
        vec![2],
        "그림은 «나» 와 «다» 사이에 있어야 한다"
    );
}

/// 거절 경로는 네이티브 함수로 확인한다 — `JsValue` 오류는 wasm 밖에서 만들 수 없다.
#[test]
fn rejected_requests_leave_no_resource_behind() {
    let (mut doc, para, control) = doc_with_table();
    let before = doc.document().bin_data_content.len();
    let good = path_json(&[(control, 0, 0)]);
    let cases: [(usize, String, &[u8]); 6] = [
        (para, good.clone(), &[]),
        (para, "[]".to_string(), PNG_1X1),
        (para, "not json".to_string(), PNG_1X1),
        (para, path_json(&[(control, 9, 0)]), PNG_1X1),
        (para, path_json(&[(control, 0, 9)]), PNG_1X1),
        (999, good, PNG_1X1),
    ];
    for (host, path, image) in cases {
        assert!(
            doc.insert_picture_in_cell_by_path_native(
                0, host, &path, 0, image, 1000, 1000, 1, 1, "png", ""
            )
            .is_err(),
            "거절해야 한다: host={host} path={path} bytes={}",
            image.len()
        );
    }
    assert_eq!(doc.document().bin_data_content.len(), before);
}
