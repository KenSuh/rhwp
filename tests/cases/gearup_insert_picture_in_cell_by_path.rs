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

type Insert<'a> = (&'a [(usize, usize, usize)], usize, (u32, u32), (u32, u32));

fn insert(
    doc: &mut HwpDocument,
    para: usize,
    (path, caret, (width, height), (natural_w, natural_h)): Insert,
) -> Result<String, String> {
    doc.insert_picture_in_cell_by_path_native(
        0,
        para,
        &path_json(path),
        caret,
        PNG_1X1,
        width,
        height,
        natural_w,
        natural_h,
        "png",
        &format!("p{natural_w}"),
    )
    .map_err(|error| error.to_string())
}

#[test]
fn picture_width_is_bounded_by_the_padding_the_cell_really_uses() {
    // 셀이 자기 안 여백을 쓰지 않으면 표 기본 여백이 그 자리를 줄인다.
    let (mut doc, para, control) = doc_with_table();
    let path = [(control, 0, 0)];
    doc.set_table_properties_native(
        0,
        para,
        control,
        r#"{"paddingLeft":9000,"paddingRight":8000}"#,
    )
    .expect("표 여백");
    doc.set_cell_properties_native(0, para, control, 0, r#"{"applyInnerMargin":false}"#)
        .expect("셀 여백 상속");
    insert(&mut doc, para, (&path, 0, (200_000, 100_000), (2, 1))).expect("삽입");
    let cell = cell_at(&doc.document().sections[0].paragraphs[para], &path);
    let picture = pictures(&cell.paragraphs[0])[0];
    let inner = cell.width - 9000 - 8000;
    assert!(
        picture.common.width <= inner,
        "상속 여백을 뺀 안쪽 폭 {inner} 를 넘는다: {}",
        picture.common.width
    );
}

#[test]
fn narrow_cells_fit_the_picture_and_unusable_cells_refuse_it() {
    let padded = |left: u32, right: u32| {
        let (mut doc, para, control) = doc_with_table();
        let width = cell_at(
            &doc.document().sections[0].paragraphs[para],
            &[(control, 0, 0)],
        )
        .width;
        let props = |inner: u32| {
            let side = (width - inner) / 2;
            format!(
                r#"{{"applyInnerMargin":true,"paddingLeft":{side},"paddingRight":{}}}"#,
                width - inner - side
            )
        };
        doc.set_cell_properties_native(0, para, control, 0, &props(left))
            .expect("셀 여백");
        let path = [(control, 0, 0)];
        let cell = cell_at(&doc.document().sections[0].paragraphs[para], &path);
        let inner =
            i64::from(cell.width) - i64::from(cell.padding.left) - i64::from(cell.padding.right);
        assert_eq!(inner, i64::from(right), "픽스처의 안쪽 폭");
        let before = doc.document().bin_data_content.len();
        let result = insert(&mut doc, para, (&path, 0, (5000, 5000), (1, 1)));
        let host = &doc.document().sections[0].paragraphs[para];
        let widths: Vec<u32> = pictures(&cell_at(host, &path).paragraphs[0])
            .iter()
            .map(|picture| picture.common.width)
            .collect();
        (
            result,
            widths,
            doc.document().bin_data_content.len() - before,
        )
    };
    for inner in [1, 700, 1199, 1766, 3000] {
        let (result, widths, added) = padded(inner, inner);
        assert!(result.is_ok(), "{inner}: {result:?}");
        assert!(widths[0] >= 1 && widths[0] <= inner, "{inner}: {widths:?}");
        assert_eq!(added, 1);
    }
    let (result, widths, added) = padded(0, 0);
    assert!(result.is_err(), "안쪽 폭이 없는 셀은 거절해야 한다");
    assert!(widths.is_empty());
    assert_eq!(added, 0, "거절한 그림의 데이터가 남았다");
}

#[test]
fn picture_dimensions_are_checked_before_any_data_is_registered() {
    // 원본 픽셀은 75 를 곱해 부호 있는 32비트 크기로 저장한다.
    const LARGEST: u32 = i32::MAX as u32 / 75;
    let (mut doc, para, control) = doc_with_table();
    let path = [(control, 0, 0)];
    let before = doc.document().bin_data_content.len();
    for natural in [
        (LARGEST + 1, 1),
        (1, LARGEST + 1),
        (30_000_000, 1),
        (1, 60_000_000),
        (u32::MAX, u32::MAX),
    ] {
        assert!(
            insert(&mut doc, para, (&path, 0, (1000, 1000), natural)).is_err(),
            "셀: {natural:?}"
        );
        assert!(
            doc.insert_picture_native(
                0,
                0,
                0,
                &[],
                PNG_1X1,
                1000,
                1000,
                natural.0,
                natural.1,
                "png",
                "",
                None,
                None
            )
            .is_err(),
            "본문: {natural:?}"
        );
    }
    assert!(
        insert(&mut doc, para, (&path, 0, (1000, u32::MAX), (1, 1))).is_err(),
        "표시 높이"
    );
    assert_eq!(doc.document().bin_data_content.len(), before);

    insert(&mut doc, para, (&path, 0, (1000, 1000), (LARGEST, LARGEST))).expect("상한은 받는다");
    let saved = doc.export_hwpx_native().expect("저장");
    let reopened = HwpDocument::from_bytes(&saved).expect("다시 열기");
    let cell = cell_at(&reopened.document().sections[0].paragraphs[para], &path);
    let picture = pictures(&cell.paragraphs[0])[0];
    assert_eq!(picture.img_dim, (LARGEST * 75, LARGEST * 75));
}

/// 저장한 셀 문단의 글자와 그림(`[설명]`)을 문서 순서로 이어 붙인다.
fn saved_order(doc: &HwpDocument, para: usize, path: &[(usize, usize, usize)]) -> String {
    let saved = doc.export_hwpx_native().expect("저장");
    let reopened = HwpDocument::from_bytes(&saved).expect("다시 열기");
    let target = &cell_at(&reopened.document().sections[0].paragraphs[para], path).paragraphs[0];
    let positions = target.control_text_positions();
    let chars: Vec<char> = target.text.chars().collect();
    let mut out = String::new();
    for at in 0..=chars.len() {
        for (control, position) in target.controls.iter().zip(&positions) {
            if let (Control::Picture(picture), true) = (control, (*position).min(chars.len()) == at)
            {
                out.push_str(&format!("[{}]", picture.common.description));
            }
        }
        out.extend(chars.get(at));
    }
    out
}

#[test]
fn consecutive_pictures_report_true_carets_and_save_in_insertion_order() {
    for nested in [false, true] {
        for (text, start, expected) in [
            ("", 0, "[p1][p2][p3]"),
            ("가나", 0, "[p1][p2][p3]가나"),
            ("가나", 1, "가[p1][p2][p3]나"),
            ("가나", 2, "가나[p1][p2][p3]"),
        ] {
            let (mut doc, para, control) = doc_with_table();
            let mut path = vec![(control, 0, 0)];
            if nested {
                let inner = doc
                    .create_table_in_cell_by_path_native(0, para, &path, 0, 1, 1, None, None, true)
                    .expect("중첩 표");
                path.push((json_usize(&inner, "controlIdx"), 0, 0));
            }
            if !text.is_empty() {
                doc.insert_text_in_cell_by_path(0, para, &path, 0, text)
                    .expect("셀 글자");
            }
            let mut caret = start;
            for natural in 1..=3 {
                let inserted =
                    insert(&mut doc, para, (&path, caret, (300, 300), (natural, 1))).expect("삽입");
                assert_eq!(json_usize(&inserted, "charOffset"), caret + 1, "{expected}");
                caret += 1;
            }
            assert_eq!(saved_order(&doc, para, &path), expected);

            // 처음 자리에 다시 넣으면 앞선 그림보다 먼저, 가운데 자리면 그 사이에 선다.
            insert(&mut doc, para, (&path, start, (300, 300), (4, 1))).expect("앞에 삽입");
            insert(&mut doc, para, (&path, start + 2, (300, 300), (5, 1))).expect("사이에 삽입");
            assert_eq!(
                saved_order(&doc, para, &path),
                expected.replace("[p1][p2]", "[p4][p1][p5][p2]")
            );
        }
    }
}
