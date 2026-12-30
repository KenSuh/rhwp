// 세로쓰기 기하 표본마다 편집 뒤 글자 보존을 확인하는 표.
mod fixture {
    include!("gearup_vertical_geometry_fixture.rs");
}
pub use fixture::{cases, Case};
use fixture::{nested, prepared, root, TEXT};
use rhwp::model::control::Control;
use rhwp::wasm_api::HwpDocument;

fn edit(doc: &mut HwpDocument, case: Case, location: (usize, usize, &str)) -> String {
    let (para, control, action) = location;
    if action == "document" {
        doc.reflow_linesegs();
        return "ok".to_owned();
    }
    let (ctrl, cell) = match case.api {
        "target-path" | "ancestor-index" => (control, 0),
        "caption-index" => (
            if case.container == "textbox" {
                doc.document().sections[0].paragraphs[para]
                    .controls
                    .iter()
                    .position(|c| matches!(c, Control::Table(_)))
                    .unwrap()
            } else {
                control
            },
            65534,
        ),
        "textbox-index" => (
            doc.document().sections[0].paragraphs[para]
                .controls
                .iter()
                .rposition(|c| matches!(c, Control::Shape(_)))
                .unwrap(),
            0,
        ),
        _ => panic!("matrix API"),
    };
    let path_api = case.api == "target-path";
    let mut native_path = vec![(
        control,
        if case.container == "caption" {
            65534
        } else {
            0
        },
        0,
    )];
    if case.container == "textbox" {
        native_path.push((0, 0, 0));
    }
    native_path.extend(std::iter::repeat_n((0, 0, 0), case.depth));
    let end = if path_api {
        nested(root(doc, para, control), case.depth).cells[0].paragraphs[0]
            .text.as_str()
            .chars()
            .count()
    } else {
        0
    };
    match action {
        "input" | "growth" => {
            let seed = if path_api { TEXT } else { "ANCESTOR" };
            let text = if action == "growth" {
                seed.repeat(8)
            } else {
                seed.to_owned()
            };
            if path_api {
                let result = doc.insert_text_in_cell_by_path(0, para, &native_path, 0, &text);
                if case.container != "table" {
                    return result.map_or_else(|e| format!("unsupported:{e:?}"), |_| "ok".to_owned());
                }
                result.unwrap();
            } else {
                doc.insert_text_in_cell(
                    0,
                    para.try_into().unwrap(),
                    ctrl.try_into().unwrap(),
                    cell,
                    0,
                    0,
                    &text,
                )
                .unwrap();
            }
        }
        "900" | "600" => {
            for size in ["1800", action] {
                let props = format!("{{\"fontSize\":{size}}}");
                if path_api {
                    let result = doc.apply_char_format_in_cell_by_path(
                        0,
                        para,
                        &native_path,
                        0,
                        end,
                        &props,
                    );
                    if case.container != "table" {
                        return result.map_or_else(|e| format!("unsupported:{e:?}"), |_| "ok".to_owned());
                    }
                    result.unwrap();
                } else {
                    doc.apply_char_format_in_cell(
                        0,
                        para,
                        ctrl,
                        usize::try_from(cell).unwrap(),
                        0,
                        0,
                        end,
                        &props,
                    )
                    .unwrap();
                }
            }
        }
        _ => panic!("matrix action"),
    }
    "ok".to_owned()
}

/// 바깥 칸이 모두 가로쓰기인 경우. 세로쓰기 칸 안의 표는 포크와 v0.9.3 모두 그리지 않는 경우가 있다.
pub fn horizontal_parent_cases() -> Vec<Case> {
    cases()
        .into_iter()
        .filter(|case| case.directions == 0)
        .collect()
}

/// 편집한 뒤 (편집 결과, 칸 문단 글, 화면에 그린 비ASCII 글) 을 돌려준다.
pub fn rendered(case: Case, action: &str) -> (String, String, String) {
    let (mut doc, para, control) = prepared(case);
    let outcome = edit(&mut doc, case, (para, control, action));
    let leaf = nested(root(&doc, para, control), case.depth);
    let stored = leaf.cells[0].paragraphs[0].text.as_str().to_owned();
    let rendered = (0..doc.page_count())
        .map(|page| doc.get_page_render_tree(page).unwrap())
        .flat_map(|tree| {
            tree.split("\"text\":\"")
                .skip(1)
                .map(|part| part.split('"').next().unwrap().to_owned())
                .collect::<Vec<_>>()
        })
        .collect::<String>()
        .chars()
        .filter(|ch| !ch.is_ascii())
        .collect::<String>();
    (outcome, stored, rendered)
}
