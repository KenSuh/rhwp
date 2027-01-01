//! 관계형 검사 — GearUp 포크 회귀 계약을 v0.9.3 공개 API 로 옮겼다.
//! 주석 갱신: 2026-12-30 21:11 KST. 원본 = GearUp 포크 `10e5ce8066` 의 `tests/cell_reflow_geometry.rs·cell_vertical_geometry_matrix.rs`.
//!
//! Visual Sweep 측정 안 함 — 독립 한컴 Print PDF 와의 일치율 근거로 쓰지 않는다.

mod baseline {
    include!("../common/gearup_vertical_baseline.rs");
}
mod geometry {
    include!("../common/gearup_reflow_geometry.rs");
}
mod matrix {
    include!("../common/gearup_vertical_geometry_matrix.rs");
}

use geometry::{fixture, Fixture, Form, TEXT};
use rhwp::model::control::Control;
use rhwp::model::shape::CaptionDirection::{Bottom, Left, Right, Top};

#[derive(Clone, Copy, Debug)]
enum Edit {
    FontSize,
    LineSpacing,
    Input,
}

/// 한/글은 줄 폭을 4 HWPUNIT 격자로 내려 저장하고 v0.9.3 도 그 규칙을 따른다(#7412).
fn line_width(capacity: i32) -> i32 {
    capacity / 4 * 4
}

fn check(form: Form, edit: Edit) {
    check_text(form, edit, TEXT);
}

fn check_text(form: Form, edit: Edit, text: &str) {
    if matches!(
        form,
        Form::Cell {
            direction: 1 | 2,
            ..
        }
    ) {
        let action = match edit {
            Edit::FontSize => "900",
            Edit::LineSpacing => "spacing",
            Edit::Input => "input",
        };
        baseline::assert_all_text_rendered(&baseline::single(form, action, text));
        return;
    }
    let mut f = fixture(
        form,
        if matches!(edit, Edit::Input) {
            None
        } else {
            Some(text)
        },
    );
    apply_edit(&mut f, edit, text);
    let para = f.paragraph();
    assert_eq!(para.text.as_str(), text, "{form:?} {edit:?}");
    assert!(
        para.line_segs.len() > 1,
        "{form:?} {edit:?}: fixture must wrap"
    );
    for line in &para.line_segs {
        assert!(
            line.segment_width == line_width(f.capacity),
            "{form:?} {edit:?}: capacity {}, got {}",
            f.capacity,
            line.segment_width
        );
        match edit {
            Edit::FontSize => assert!(
                (899..=901).contains(&line.line_height),
                "{form:?}: new font metrics {}",
                line.line_height
            ),
            Edit::LineSpacing => assert_eq!(
                line.line_spacing,
                line.line_height * 2,
                "{form:?}: new spacing"
            ),
            Edit::Input => {}
        }
    }
    let tree = f.doc.get_page_render_tree(0).unwrap();
    let rendered: String = tree
        .split("\"text\":\"")
        .skip(1)
        .map(|s| s.split('"').next().unwrap())
        .collect();
    assert_eq!(rendered, text, "{form:?} {edit:?}: native rendered text");
    assert!(
        f.doc.render_page_svg(0).unwrap().contains("<svg"),
        "{form:?} {edit:?}: SVG render"
    );
}

fn apply_edit(f: &mut Fixture, edit: Edit, text: &str) {
    let end = text.chars().count();
    match (edit, &f.path) {
        (Edit::FontSize, Some(path)) => {
            f.doc
                .apply_char_format_in_cell_by_path_api(
                    0,
                    f.para_idx as u32,
                    path,
                    0,
                    end as u32,
                    "{\"fontSize\":900}",
                )
                .unwrap();
        }
        (Edit::LineSpacing, Some(path)) => {
            f.doc
                .apply_para_format_in_cell_by_path_api(
                    0,
                    f.para_idx as u32,
                    path,
                    "{\"lineSpacing\":300,\"lineSpacingType\":\"Percent\"}",
                )
                .unwrap();
        }
        (Edit::Input, Some(path)) => {
            f.doc
                .insert_text_in_cell_by_path_api(0, f.para_idx.try_into().unwrap(), path, 0, text)
                .unwrap();
        }
        (Edit::FontSize, None) => {
            f.doc
                .apply_char_format_in_cell(
                    0,
                    f.para_idx,
                    f.control_idx,
                    f.cell_idx,
                    0,
                    0,
                    end,
                    "{\"fontSize\":900}",
                )
                .unwrap();
        }
        (Edit::LineSpacing, None) => {
            f.doc
                .apply_para_format_in_cell(
                    0,
                    f.para_idx,
                    f.control_idx,
                    f.cell_idx,
                    0,
                    "{\"lineSpacing\":300,\"lineSpacingType\":\"Percent\"}",
                )
                .unwrap();
        }
        (Edit::Input, None) => {
            f.doc
                .insert_text_in_cell(
                    0,
                    f.para_idx.try_into().unwrap(),
                    f.control_idx.try_into().unwrap(),
                    f.cell_idx.try_into().unwrap(),
                    0,
                    0,
                    text,
                )
                .unwrap();
        }
    }
}

fn remove_capacity(f: &mut Fixture, form: Form, both_axes: bool) {
    let mut model = f.doc.document().clone();
    let mut control = &mut model.sections[0].paragraphs[f.para_idx].controls[f.control_idx];
    if matches!(form, Form::Cell { nested: true, .. }) {
        let Control::Table(table) = control else {
            panic!("outer table")
        };
        control = &mut table.cells[0].paragraphs[0].controls[0];
    }
    match control {
        Control::Table(table) if matches!(form, Form::Cell { .. }) => {
            table.common.height = 0;
            for cell in &mut table.cells {
                if cell.text_direction == 0 || both_axes {
                    cell.width = 0;
                }
                if cell.text_direction != 0 || both_axes {
                    cell.height = 0;
                }
            }
        }
        Control::Table(table) => match table.caption.as_ref().unwrap().direction {
            // v0.9.3 은 표 캡션 줄 폭을 칸 폭 합이 아니라 저장된 캡션 폭에서 얻는다.
            Top | Bottom => table.caption.as_mut().unwrap().max_width = 0,
            Left | Right => table.caption.as_mut().unwrap().width = 0,
        },
        Control::Shape(shape) => {
            shape.common_mut().width = 0;
            if both_axes {
                shape.common_mut().height = 0;
            }
        }
        Control::Picture(pic) => {
            match pic.caption.as_ref().unwrap().direction {
                Top | Bottom => pic.common.width = 0,
                Left | Right => pic.caption.as_mut().unwrap().width = 0,
            }
            if both_axes {
                pic.common.height = 0;
            }
        }
        _ => panic!("fixture geometry"),
    }
    f.doc.set_document(model);
}

#[test]
fn unavailable_geometry_matrix_preserves_horizontal_segments_and_vertical_text() {
    let mut forms = Vec::new();
    for direction in [0, 1, 2] {
        for merged in [false, true] {
            for nested in [false, true] {
                for inherited in [false, true] {
                    forms.push(Form::Cell {
                        direction,
                        merged,
                        nested,
                        inherited,
                    });
                }
            }
        }
    }
    forms.extend([
        Form::TextBox { rotation: 0 },
        Form::TextBox { rotation: 90 },
    ]);
    for direction in [Top, Bottom, Left, Right] {
        forms.push(Form::TableCaption {
            direction,
            merged: false,
            spacing: 0,
        });
        forms.push(Form::TableCaption {
            direction,
            merged: true,
            spacing: 200,
        });
        forms.push(Form::PictureCaption(direction));
    }
    let mut scenarios = 0;
    for form in forms {
        for both_axes in [false, true] {
            for by_index in [false, true] {
                for edit in [Edit::FontSize, Edit::LineSpacing, Edit::Input] {
                    if matches!(
                        form,
                        Form::Cell {
                            direction: 1 | 2,
                            ..
                        }
                    ) {
                        if by_index && matches!(form, Form::Cell { nested: true, .. }) {
                            continue;
                        }
                        let action = match edit {
                            Edit::FontSize => "900",
                            Edit::LineSpacing => "spacing",
                            Edit::Input => "input",
                        };
                        baseline::assert_all_text_rendered(&baseline::unavailable(
                            form, by_index, both_axes, action,
                        ));
                        scenarios += 1;
                        continue;
                    }
                    let mut f = fixture(form, Some(TEXT));
                    if by_index {
                        if matches!(form, Form::Cell { nested: true, .. }) {
                            continue;
                        }
                        f.path = None;
                    }
                    apply_edit(&mut f, Edit::FontSize, TEXT);
                    remove_capacity(&mut f, form, both_axes);
                    let mut expected_para = f.paragraph().clone();
                    if matches!(edit, Edit::Input) {
                        for segment in &mut expected_para.line_segs {
                            if segment.text_start > 0 {
                                segment.text_start += u32::try_from(TEXT.chars().count()).unwrap();
                            }
                        }
                    }
                    let old = format!("{:?}", expected_para.line_segs);
                    apply_edit(&mut f, edit, TEXT);
                    assert_eq!(
                        format!("{:?}", f.paragraph().line_segs),
                        old,
                        "{form:?} {edit:?} both={both_axes} index={by_index}"
                    );
                    let expected = if matches!(edit, Edit::Input) {
                        TEXT.repeat(2)
                    } else {
                        TEXT.to_string()
                    };
                    assert_eq!(f.paragraph().text.as_str(), expected);
                    f.doc.reflow_linesegs();
                    assert_eq!(
                        format!("{:?}", f.paragraph().line_segs),
                        old,
                        "{form:?}: document reflow must preserve unavailable geometry"
                    );
                    scenarios += 1;
                }
            }
        }
    }
    assert_eq!(scenarios, 384);
}

#[test]
fn table_caption_lines_ignore_unusable_cell_widths() {
    for direction in [Top, Bottom] {
        for (width, span) in [(u32::MAX, 1), (5291, 3), (5291, 0), (3000, 2)] {
            for edit in [Edit::FontSize, Edit::LineSpacing, Edit::Input] {
                let mut f = fixture(
                    Form::TableCaption {
                        direction,
                        merged: false,
                        spacing: 200,
                    },
                    Some(TEXT),
                );
                apply_edit(&mut f, Edit::FontSize, TEXT);
                let mut model = f.doc.document().clone();
                let Control::Table(table) =
                    &mut model.sections[0].paragraphs[f.para_idx].controls[f.control_idx]
                else {
                    panic!("table")
                };
                for cell in &mut table.cells {
                    cell.width = if span == 2 && cell.col == 1 {
                        5000
                    } else {
                        width
                    };
                    cell.col_span = if span == 2 && cell.col == 1 { 1 } else { span };
                }
                if width == u32::MAX {
                    table.col_count = 1;
                    table.cells.retain(|cell| cell.col == 0);
                }
                f.doc.set_document(model);
                apply_edit(&mut f, edit, TEXT);
                let lines = &f.paragraph().line_segs;
                assert!(lines.len() > 1);
                assert!(
                    lines
                        .iter()
                        .all(|line| line.segment_width == line_width(f.capacity)),
                    "caption {direction:?} {edit:?} width={width} span={span}"
                );
            }
        }
    }
}

#[test]
fn zero_cross_axis_reflows_horizontal_and_keeps_vertical_text() {
    for direction in [0, 1, 2] {
        for by_index in [false, true] {
            let form = Form::Cell {
                direction,
                merged: false,
                nested: false,
                inherited: false,
            };
            if direction != 0 {
                baseline::assert_all_text_rendered(&baseline::cross(form, by_index));
                continue;
            }
            let mut f = fixture(form, Some(TEXT));
            if by_index {
                f.path = None;
            }
            let mut model = f.doc.document().clone();
            let Control::Table(table) =
                &mut model.sections[0].paragraphs[f.para_idx].controls[f.control_idx]
            else {
                panic!("table")
            };
            for cell in &mut table.cells {
                if direction == 0 {
                    cell.height = 0;
                } else {
                    cell.width = 0;
                }
            }
            f.doc.set_document(model);
            apply_edit(&mut f, Edit::FontSize, TEXT);
            assert!(f.paragraph().line_segs.len() > 1);
            assert!(f.paragraph().line_segs.iter().all(|line| {
                line.segment_width == line_width(f.capacity)
                    && (899..=901).contains(&line.line_height)
            }));
        }
    }
}

#[test]
fn automatic_height_vertical_cell_renders_all_text() {
    for direction in [1, 2] {
        for by_index in [false, true] {
            let form = Form::Cell {
                direction,
                merged: false,
                nested: false,
                inherited: false,
            };
            baseline::assert_all_text_rendered(&baseline::unavailable(
                form, by_index, false, "900",
            ));
        }
    }
}

#[test]
fn vertical_latin_rotated_and_upright_geometry_renders_all_text() {
    let text = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    for direction in [1, 2] {
        for edit in [Edit::FontSize, Edit::LineSpacing, Edit::Input] {
            check_text(
                Form::Cell {
                    direction,
                    merged: true,
                    nested: false,
                    inherited: false,
                },
                edit,
                text,
            );
        }
    }
}

macro_rules! matrix {
    ($font:ident, $spacing:ident, $input:ident, $form:expr) => {
        #[test]
        fn $font() {
            check($form, Edit::FontSize);
        }
        #[test]
        fn $spacing() {
            check($form, Edit::LineSpacing);
        }
        #[test]
        fn $input() {
            check($form, Edit::Input);
        }
    };
}

matrix!(
    cell_font,
    cell_spacing,
    cell_input,
    Form::Cell {
        direction: 0,
        merged: false,
        nested: false,
        inherited: false
    }
);
matrix!(
    vertical_rotate_font,
    vertical_rotate_spacing,
    vertical_rotate_input,
    Form::Cell {
        direction: 1,
        merged: false,
        nested: false,
        inherited: false
    }
);
matrix!(
    vertical_upright_font,
    vertical_upright_spacing,
    vertical_upright_input,
    Form::Cell {
        direction: 2,
        merged: false,
        nested: false,
        inherited: false
    }
);
matrix!(
    inherited_vertical_font,
    inherited_vertical_spacing,
    inherited_vertical_input,
    Form::Cell {
        direction: 1,
        merged: false,
        nested: false,
        inherited: true
    }
);
matrix!(
    merged_font,
    merged_spacing,
    merged_input,
    Form::Cell {
        direction: 0,
        merged: true,
        nested: false,
        inherited: false
    }
);
matrix!(
    merged_vertical_font,
    merged_vertical_spacing,
    merged_vertical_input,
    Form::Cell {
        direction: 1,
        merged: true,
        nested: false,
        inherited: false
    }
);
matrix!(
    nested_font,
    nested_spacing,
    nested_input,
    Form::Cell {
        direction: 0,
        merged: false,
        nested: true,
        inherited: false
    }
);
matrix!(
    nested_vertical_font,
    nested_vertical_spacing,
    nested_vertical_input,
    Form::Cell {
        direction: 1,
        merged: false,
        nested: true,
        inherited: false
    }
);
matrix!(
    nested_upright_font,
    nested_upright_spacing,
    nested_upright_input,
    Form::Cell {
        direction: 2,
        merged: false,
        nested: true,
        inherited: false
    }
);
matrix!(
    textbox_font,
    textbox_spacing,
    textbox_input,
    Form::TextBox { rotation: 0 }
);
matrix!(
    rotated_textbox_font,
    rotated_textbox_spacing,
    rotated_textbox_input,
    Form::TextBox { rotation: 90 }
);
matrix!(
    caption_top_font,
    caption_top_spacing,
    caption_top_input,
    Form::TableCaption {
        direction: Top,
        merged: false,
        spacing: 0
    }
);
matrix!(
    caption_bottom_font,
    caption_bottom_spacing,
    caption_bottom_input,
    Form::TableCaption {
        direction: Bottom,
        merged: false,
        spacing: 0
    }
);
matrix!(
    caption_left_font,
    caption_left_spacing,
    caption_left_input,
    Form::TableCaption {
        direction: Left,
        merged: false,
        spacing: 0
    }
);
matrix!(
    caption_right_font,
    caption_right_spacing,
    caption_right_input,
    Form::TableCaption {
        direction: Right,
        merged: false,
        spacing: 0
    }
);
matrix!(
    caption_merged_font,
    caption_merged_spacing,
    caption_merged_input,
    Form::TableCaption {
        direction: Bottom,
        merged: true,
        spacing: 0
    }
);
matrix!(
    caption_spaced_font,
    caption_spaced_spacing,
    caption_spaced_input,
    Form::TableCaption {
        direction: Top,
        merged: false,
        spacing: 200
    }
);
matrix!(
    picture_top_font,
    picture_top_spacing,
    picture_top_input,
    Form::PictureCaption(Top)
);
matrix!(
    picture_bottom_font,
    picture_bottom_spacing,
    picture_bottom_input,
    Form::PictureCaption(Bottom)
);
matrix!(
    picture_left_font,
    picture_left_spacing,
    picture_left_input,
    Form::PictureCaption(Left)
);
matrix!(
    picture_right_font,
    picture_right_spacing,
    picture_right_input,
    Form::PictureCaption(Right)
);

#[test]
fn vertical_cells_render_all_text_after_actual_edits() {
    let actual = baseline::census();
    let actual: Vec<_> = actual.lines().collect();
    assert_eq!(actual.len(), 1128);
    for row in actual {
        baseline::assert_all_text_rendered(row);
    }
}

#[test]
fn vertical_positive_geometry_renders_all_text_after_input_and_different_font_size() {
    use geometry::{fixture, Form, TEXT};
    use rhwp::model::control::Control;
    for direction in [1, 2] {
        for by_index in [false, true] {
            let form = Form::Cell {
                direction,
                merged: false,
                nested: false,
                inherited: false,
            };
            let mut f = fixture(form, Some(TEXT));
            let mut model = f.doc.document().clone();
            let Control::Table(table) =
                &mut model.sections[0].paragraphs[f.para_idx].controls[f.control_idx]
            else {
                panic!("table")
            };
            table.row_count = 1;
            table.col_count = 1;
            table.cells.retain(|cell| cell.row == 0 && cell.col == 0);
            table.cells[0].width = 20000;
            table.cells[0].height = 60000;
            // 한 칸 표라 선언 크기는 칸 크기에 좌우 셀 간격을 더한 값이다.
            table.common.width = 20000 + 2 * u32::try_from(table.cell_spacing.max(0)).unwrap();
            table.common.height = 60000;
            f.doc.set_document(model);
            if by_index {
                f.path = None;
            }
            baseline::edit(&mut f, "900", TEXT);
            baseline::edit(&mut f, "input", TEXT);
            let expected = TEXT.repeat(2);
            let rendered = baseline::render_text(&f);
            assert_eq!(rendered.chars().count(), 112);
            assert_eq!(rendered, expected);
            baseline::edit(&mut f, "600", TEXT);
            let shape_id = usize::try_from(f.paragraph().char_shape_id_at(0).unwrap()).unwrap();
            assert_eq!(
                f.doc.document().doc_info.char_shapes[shape_id].base_size,
                600
            );
            let rendered = baseline::render_text(&f);
            assert_eq!(rendered.chars().count(), 112);
            assert_eq!(rendered, expected);
        }
    }
}

#[test]
fn vertical_geometry_matrix_renders_all_text_after_edits() {
    let cases = matrix::horizontal_parent_cases();
    assert_eq!(cases.len(), 1728);
    let mut lost = Vec::new();
    for case in cases {
        for action in ["document", "input", "900", "600", "growth"] {
            let (outcome, stored, rendered) = matrix::rendered(case, action);
            if outcome == "ok" && !rendered.contains(&stored) {
                lost.push(format!(
                    "{case:?}:{action}: {} of {}",
                    rendered.chars().count(),
                    stored.chars().count()
                ));
            }
        }
    }
    assert!(
        lost.is_empty(),
        "{} lost: {:#?}",
        lost.len(),
        &lost[..lost.len().min(20)]
    );
}
