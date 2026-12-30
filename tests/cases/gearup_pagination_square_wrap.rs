//! 관계형 검사 — 쪽을 채우는 어울림(Square) 표 뒤 문단이 다음 쪽으로 가는지 본다.
//! 주석 갱신: 2026-12-30 (KST). 원본 = GearUp 포크 `tests/pagination_square_wrap.rs`(ab4d1e92ba).
//!
//! 시각 측정 없음 — 합성 문단의 쪽 소속만 본다. 포크 검사는 옛 `Paginator` 를 직접 불렀지만
//! v0.9.3 은 그 엔진을 `RHWP_USE_PAGINATOR=1` 폴백으로만 쓴다. 그래서 제품이 실제로 쓰는
//! 경로(`HwpDocument` → 조판 엔진 → 쪽 렌더 트리)로 같은 관계를 검사한다.
use rhwp::model::control::Control;
use rhwp::model::page::PageDef;
use rhwp::model::paragraph::{LineSeg, Paragraph};
use rhwp::model::shape::{CommonObjAttr, HorzRelTo, TextWrap, VertRelTo};
use rhwp::model::table::{Cell, Table};
use rhwp::wasm_api::HwpDocument;

fn a4_page_def() -> PageDef {
    PageDef {
        width: 59_528,
        height: 84_188,
        margin_left: 8_504,
        margin_right: 8_504,
        margin_top: 5_669,
        margin_bottom: 4_252,
        margin_header: 4_252,
        margin_footer: 4_252,
        margin_gutter: 0,
        ..Default::default()
    }
}

/// 저장 줄이 없는(= 편집기가 새로 조판하는) 본문 문단.
fn make_text_paragraph(text: &str) -> Paragraph {
    let chars = text.chars().count() as u32;
    Paragraph {
        text: text.to_string(),
        char_offsets: (0..chars).collect(),
        char_count: chars + 1,
        ..Default::default()
    }
}

fn make_square_table_paragraph(table_width: u32, table_height: u32) -> Paragraph {
    {
        let mut paragraph_value = Paragraph::default();

        paragraph_value.line_segs = vec![LineSeg {
            line_height: 1_000,
            text_height: 1_000,
            baseline_distance: 850,
            line_spacing: 600,
            segment_width: 42_520,
            tag: LineSeg::TAG_SINGLE_SEGMENT_LINE,
            ..Default::default()
        }];

        paragraph_value.controls = vec![Control::Table(Box::new(Table {
            row_count: 1,
            col_count: 1,
            cells: vec![Cell {
                row: 0,
                col: 0,
                row_span: 1,
                col_span: 1,
                height: table_height,
                width: table_width,
                ..Default::default()
            }],
            common: CommonObjAttr {
                text_wrap: TextWrap::Square,
                vert_rel_to: VertRelTo::Para,
                horz_rel_to: HorzRelTo::Para,
                height: table_height,
                width: table_width,
                ..Default::default()
            },
            ..Default::default()
        }))];
        paragraph_value
    }
}

fn make_mixed_heading_and_square_table_paragraph() -> Paragraph {
    {
        let mut paragraph_value = Paragraph::default();

        paragraph_value.line_segs = vec![LineSeg {
            line_height: 3_000,
            line_spacing: 600,
            segment_width: 42_520,
            ..Default::default()
        }];

        paragraph_value.controls = vec![
            Control::Table(Box::new(Table {
                row_count: 1,
                col_count: 1,
                cells: vec![Cell {
                    row: 0,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    height: 2_714,
                    width: 30_000,
                    ..Default::default()
                }],
                common: CommonObjAttr {
                    treat_as_char: true,
                    text_wrap: TextWrap::TopAndBottom,
                    height: 2_714,
                    width: 30_000,
                    ..Default::default()
                },
                ..Default::default()
            })),
            Control::Table(Box::new(Table {
                row_count: 1,
                col_count: 1,
                cells: vec![Cell {
                    row: 0,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    height: 58_000,
                    width: 41_900,
                    ..Default::default()
                }],
                common: CommonObjAttr {
                    text_wrap: TextWrap::Square,
                    vert_rel_to: VertRelTo::Para,
                    horz_rel_to: HorzRelTo::Para,
                    height: 58_000,
                    width: 41_900,
                    ..Default::default()
                },
                ..Default::default()
            })),
        ];
        paragraph_value
    }
}

fn make_tac_heading_and_in_front_table_paragraph() -> Paragraph {
    {
        let mut paragraph_value = Paragraph::default();

        paragraph_value.line_segs = vec![LineSeg {
            line_height: 3_000,
            segment_width: 42_520,
            ..Default::default()
        }];

        paragraph_value.controls = vec![
            Control::Table(Box::new(Table {
                row_count: 1,
                col_count: 1,
                cells: vec![Cell {
                    row: 0,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    height: 58_000,
                    width: 30_000,
                    ..Default::default()
                }],
                common: CommonObjAttr {
                    treat_as_char: true,
                    text_wrap: TextWrap::TopAndBottom,
                    height: 58_000,
                    width: 30_000,
                    ..Default::default()
                },
                ..Default::default()
            })),
            Control::Table(Box::new(Table {
                row_count: 1,
                col_count: 1,
                cells: vec![Cell {
                    row: 0,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    height: 58_000,
                    width: 30_000,
                    ..Default::default()
                }],
                common: CommonObjAttr {
                    text_wrap: TextWrap::InFrontOfText,
                    height: 58_000,
                    width: 30_000,
                    ..Default::default()
                },
                ..Default::default()
            })),
        ];
        paragraph_value
    }
}

#[derive(Debug)]
struct Box2 {
    page: u32,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// 렌더 트리에서 `marker` 바로 뒤(표) 또는 바로 앞(글자)의 bbox 를 읽는다.
fn number_after(text: &str, key: &str) -> f64 {
    let at = text.find(key).unwrap() + key.len();
    text[at..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-'))
        .collect::<String>()
        .parse()
        .unwrap()
}

fn bbox(page: u32, text: &str) -> Box2 {
    let at = text.find("\"bbox\":").unwrap();
    let text = &text[at..];
    Box2 {
        page,
        x: number_after(text, "\"x\":"),
        y: number_after(text, "\"y\":"),
        w: number_after(text, "\"w\":"),
        h: number_after(text, "\"h\":"),
    }
}

/// 표 문단 + 긴 본문 문단을 제품 경로로 조판하고 (자리를 차지하는 표들, 본문 글줄들)을 낸다.
fn layout(first: Paragraph, following: &str) -> (Vec<Box2>, Vec<Box2>) {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document().unwrap();
    let mut model = doc.document().clone();
    model.sections[0].section_def.page_def = a4_page_def();
    model.sections[0].paragraphs = vec![first, make_text_paragraph(following)];
    doc.set_document(model);

    let mut tables = Vec::new();
    let mut lines = Vec::new();
    for page in 0..doc.page_count() {
        let tree = doc.get_page_render_tree(page).unwrap();
        for (at, _) in tree.match_indices("\"type\":\"Table\"") {
            tables.push(bbox(page, &tree[at..]));
        }
        for (at, _) in tree.match_indices("\"type\":\"TextRun\"") {
            let line = bbox(page, &tree[at..]);
            if line.w > 0.0 {
                lines.push(line);
            }
        }
    }
    assert!(
        lines.len() > 40,
        "본문이 여러 줄이어야 한다: {}",
        lines.len()
    );
    (tables, lines)
}

/// 글줄이 본문 영역 안에 있고, 자리를 차지하는 표와 겹치지 않는다.
fn assert_lines_clear_tables(tables: &[Box2], lines: &[Box2]) {
    let page = a4_page_def();
    let px = |hwpunit: u32| f64::from(hwpunit) * 96.0 / 7200.0;
    let bottom = px(page.height - page.margin_bottom - page.margin_footer);
    for line in lines {
        assert!(
            line.y + line.h <= bottom + 0.5,
            "글줄이 본문 아래로 넘쳤다: {line:?} bottom={bottom}"
        );
        for table in tables.iter().filter(|table| table.page == line.page) {
            let apart = line.x >= table.x + table.w - 0.5
                || line.x + line.w <= table.x + 0.5
                || line.y >= table.y + table.h - 0.5
                || line.y + line.h <= table.y + 0.5;
            assert!(apart, "글줄이 표와 겹쳤다: {line:?} {table:?}");
        }
    }
}

fn long_text() -> String {
    "업종 구분 방법을 적는다. ".repeat(220)
}

#[test]
fn in_front_table_does_not_disable_tac_height_correction() {
    let (tables, lines) = layout(
        make_tac_heading_and_in_front_table_paragraph(),
        &long_text(),
    );
    // 글앞으로 표는 자리를 차지하지 않는다. 글자처럼 취급하는 표가 쓰고 남은 첫 쪽 자리에
    // 본문이 바로 이어지므로 첫 글줄은 표와 같은 쪽에 있다.
    assert_eq!(lines[0].page, tables[0].page);
}

#[test]
fn mixed_tac_heading_and_square_table_reserves_square_table_height() {
    let (tables, lines) = layout(
        make_mixed_heading_and_square_table_paragraph(),
        &long_text(),
    );
    assert_eq!(tables.len(), 2);
    assert_lines_clear_tables(&tables, &lines);
}

#[test]
fn square_wrap_table_that_fills_page_paginates_following_paragraph() {
    // 본문 폭을 채워 옆에 글이 들어갈 자리가 없는 표와, 옆에 자리가 남는 좁은 표.
    for width in [41_900, 30_000] {
        let (tables, lines) = layout(make_square_table_paragraph(width, 58_000), &long_text());
        assert_eq!(tables.len(), 1);
        assert!(lines.last().unwrap().page > tables[0].page, "{width}");
        assert_lines_clear_tables(&tables, &lines);
    }
}
