//! Checked offset-family builders never hand back a null shape.
//!
//! `Build`, `Perform` and `MakeThickSolidByJoin` can raise `Standard_Failure`
//! and can report `IsDone()` with a **null** `Shape()` (an offset that collapses
//! every shell). Before 0.5.1 a caller had to pair `IsDone()` and
//! `Shape().IsNull()` by hand and still risked a `ShapeType()` fault on the null
//! it missed; the checked twins perform and validate in one call
//! (ferrocad/ferrocad#82).

use opencascade_sys as ffi;

fn box_shape(x: f64, y: f64, z: f64) -> cxx::UniquePtr<ffi::topo_ds::TopoDS_Shape> {
    let origin = ffi::gp::new_point(0.0, 0.0, 0.0);
    let mut make =
        ffi::b_rep_prim_api::BRepPrimAPI_MakeBox_new(&origin, x, y, z).expect("a box constructor");
    ffi::b_rep_prim_api::BRepPrimAPI_MakeBox_shape(make.pin_mut()).expect("a box shape")
}

#[test]
fn a_valid_thick_solid_is_returned_through_the_checked_path() {
    let solid = box_shape(50.0, 50.0, 50.0);
    let closing = ffi::top_tools::new_list_of_shape();
    let mut op = ffi::b_rep_offset_api::BRepOffsetAPI_MakeThickSolid_new();
    let progress = ffi::message::Message_ProgressRange_new();

    let shape = ffi::b_rep_offset_api::BRepOffsetAPI_MakeThickSolid_make_thick_solid_by_join_shape(
        op.pin_mut(),
        &solid,
        &closing,
        -5.0,
        1e-3,
        ffi::b_rep_offset_api::BRepOffset_Mode::BRepOffset_Skin,
        false,
        false,
        ffi::geom_abs::GeomAbs_JoinType::GeomAbs_Arc,
        false,
        &progress,
    )
    .expect("a hollow box");

    assert!(!shape.IsNull(), "the checked twin yields a real shape");
}

#[test]
fn an_offset_that_collapses_the_shell_is_an_error_not_a_null() {
    // A 10 mm plate hollowed by 8 mm on each side inverts the inner shell; OCCT
    // drops the collapsed shell and can report done with a null result.
    let solid = box_shape(50.0, 50.0, 10.0);
    let closing = ffi::top_tools::new_list_of_shape();
    let mut op = ffi::b_rep_offset_api::BRepOffsetAPI_MakeThickSolid_new();
    let progress = ffi::message::Message_ProgressRange_new();

    match ffi::b_rep_offset_api::BRepOffsetAPI_MakeThickSolid_make_thick_solid_by_join_shape(
        op.pin_mut(),
        &solid,
        &closing,
        -8.0,
        1e-3,
        ffi::b_rep_offset_api::BRepOffset_Mode::BRepOffset_Skin,
        false,
        false,
        ffi::geom_abs::GeomAbs_JoinType::GeomAbs_Arc,
        false,
        &progress,
    ) {
        Err(_) => {},
        Ok(shape) => {
            panic!("a collapsed offset must not be reported as a shape (null = {})", shape.IsNull())
        },
    }
}

#[test]
fn a_valid_planar_offset_is_returned_through_the_checked_path() {
    // Offset the first face of a box outward; the planar offset of a closed
    // wire is a closed wire, so the result is a real shape.
    let solid = box_shape(20.0, 20.0, 20.0);
    let faces =
        ffi::top_exp::TopExp_Explorer_new(&solid, ffi::top_abs::TopAbs_ShapeEnum::TopAbs_FACE);
    let face = ffi::topo_ds::TopoDS_Face_to_owned(ffi::topo_ds::TopoDS::Face(faces.Current()));
    let mut op = ffi::b_rep_offset_api::BRepOffsetAPI_MakeOffset_face_new(
        &face,
        ffi::geom_abs::GeomAbs_JoinType::GeomAbs_Arc,
    );

    let shape =
        ffi::b_rep_offset_api::BRepOffsetAPI_MakeOffset_perform_shape(op.pin_mut(), 2.0, 0.0)
            .expect("an outward planar offset");
    assert!(!shape.IsNull(), "the checked twin yields a real shape");
}
