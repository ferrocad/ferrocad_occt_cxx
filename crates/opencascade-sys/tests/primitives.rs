//! Degenerate primitive input is a `Result::Err`, not an abort or a null shape.
//!
//! The `BRepPrimAPI_Make*` constructors raise `Standard_Failure` for some
//! degenerate input and accept others, and OCCT can report `IsDone()` with a
//! **null** `Shape()` (a revolve whose profile lies on its axis). Before 0.5.0
//! the bare constructor/`Shape()` bindings let the raise terminate through a
//! `noexcept` cxx shim, and let the null shape reach a `ShapeType()` fault
//! downstream (ferrocad/ferrocad#40, #79).

use opencascade_sys as ffi;

#[test]
fn constructors_that_raise_are_reported_instead_of_aborting() {
    let origin = ffi::gp::new_point(0.0, 0.0, 0.0);
    let direction = ffi::gp::gp::DZ();
    let axis = ffi::gp::gp_Ax2_new(&origin, direction);

    assert!(ffi::b_rep_prim_api::BRepPrimAPI_MakeSphere_new(&axis, -1.0, 0.0).is_err());
    assert!(ffi::b_rep_prim_api::BRepPrimAPI_MakeCone_new(&axis, -1.0, 2.0, 1.0, 0.0).is_err());
    // Two identical radii are not a cone.
    assert!(ffi::b_rep_prim_api::BRepPrimAPI_MakeCone_new(&axis, 1.0, 1.0, 1.0, 0.0).is_err());
    assert!(ffi::b_rep_prim_api::BRepPrimAPI_MakeBox_new(&origin, 10.0, 10.0, 10.0).is_ok());
}

#[test]
fn builds_that_raise_or_produce_null_are_reported() {
    let origin = ffi::gp::new_point(0.0, 0.0, 0.0);
    let direction = ffi::gp::gp::DZ();
    let axis = ffi::gp::gp_Ax2_new(&origin, direction);

    // The box constructor accepts a zero extent; the build raises.
    let mut zero_box = ffi::b_rep_prim_api::BRepPrimAPI_MakeBox_new(&origin, 0.0, 1.0, 1.0)
        .expect("the constructor accepts it");
    assert!(
        ffi::b_rep_prim_api::BRepPrimAPI_MakeBox_shape(zero_box.pin_mut()).is_err(),
        "a zero-extent box has no solid"
    );

    let mut negative_cylinder = ffi::b_rep_prim_api::BRepPrimAPI_MakeCylinder_new(&axis, -1.0, 1.0)
        .expect("the constructor accepts it");
    assert!(
        ffi::b_rep_prim_api::BRepPrimAPI_MakeCylinder_shape(negative_cylinder.pin_mut()).is_err(),
        "a negative radius has no cylinder"
    );
}

#[test]
fn an_on_axis_revolve_is_an_error_not_a_null_shape() {
    let mut on_axis = ffi::b_rep_builder_api::BRepBuilderAPI_MakeEdge_gp_Pnt_gp_Pnt(
        &ffi::gp::new_point(0.0, 0.0, 0.0),
        &ffi::gp::new_point(10.0, 0.0, 0.0),
    );
    let profile = ffi::topo_ds::TopoDS_Shape_to_owned(ffi::topo_ds::cast_edge_to_shape(
        on_axis.pin_mut().Edge(),
    ));
    let rev_origin = ffi::gp::new_point(0.0, 0.0, 0.0);
    let rev_dir = ffi::gp::gp_Dir_new(1.0, 0.0, 0.0);
    let rev_axis = ffi::gp::gp_Ax1_new(&rev_origin, &rev_dir);

    let mut revol = ffi::b_rep_prim_api::BRepPrimAPI_MakeRevol_new(
        &profile,
        &rev_axis,
        std::f64::consts::TAU,
        true,
    )
    .expect("the constructor does not reject it");
    assert!(
        ffi::b_rep_prim_api::BRepPrimAPI_MakeRevol_shape(revol.pin_mut()).is_err(),
        "an on-axis profile revolves into a null shape, which must be an error"
    );
}

#[test]
fn a_valid_box_builds_through_the_checked_path() {
    let origin = ffi::gp::new_point(0.0, 0.0, 0.0);
    let mut make = ffi::b_rep_prim_api::BRepPrimAPI_MakeBox_new(&origin, 10.0, 10.0, 10.0)
        .expect("a box constructor");
    let shape =
        ffi::b_rep_prim_api::BRepPrimAPI_MakeBox_shape(make.pin_mut()).expect("a box shape");
    assert!(!shape.IsNull(), "a valid box has a shape");
}
