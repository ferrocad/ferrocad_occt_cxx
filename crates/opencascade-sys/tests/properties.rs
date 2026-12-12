//! The adaptive Gauss property overloads integrate a trimmed face's boundary.
//!
//! The fixed-order `VolumeProperties`/`SurfaceProperties` calls use a single
//! quadrature rule over each face's parameter domain. When a face is trimmed by
//! a curve that turns sharply — the classic case is two near-tangent cylinders,
//! whose intersection has a cusp at the end of each loop — that rule can be
//! badly wrong while the solid itself is right. The adaptive overloads refine
//! until the estimated relative error is below `eps`; this test pins that they
//! are wired and return the accurate numbers for such a bicylinder
//! (ferrocad/ferrocad#106).

use opencascade_sys as ffi;

/// `A ∩ B` for a cylinder of radius `r1` along x and one of radius `r2` along y.
fn bicylinder(r1: f64, r2: f64) -> cxx::UniquePtr<ffi::topo_ds::TopoDS_Shape> {
    let a_origin = ffi::gp::new_point(-15.0, 0.0, 0.0);
    let a_dir = ffi::gp::gp_Dir_new(1.0, 0.0, 0.0);
    let a_axis = ffi::gp::gp_Ax2_new(&a_origin, &a_dir);
    let mut a = ffi::b_rep_prim_api::BRepPrimAPI_MakeCylinder_new(&a_axis, r1, 30.0)
        .expect("a positive cylinder radius");
    let a = ffi::b_rep_prim_api::BRepPrimAPI_MakeCylinder_shape(a.pin_mut())
        .expect("a cylinder shape");

    let b_origin = ffi::gp::new_point(0.0, -15.0, 0.0);
    let b_dir = ffi::gp::gp_Dir_new(0.0, 1.0, 0.0);
    let b_axis = ffi::gp::gp_Ax2_new(&b_origin, &b_dir);
    let mut b = ffi::b_rep_prim_api::BRepPrimAPI_MakeCylinder_new(&b_axis, r2, 30.0)
        .expect("a positive cylinder radius");
    let b = ffi::b_rep_prim_api::BRepPrimAPI_MakeCylinder_shape(b.pin_mut())
        .expect("a cylinder shape");

    let mut common = ffi::b_rep_algo_api::BRepAlgoAPI_Common_new(
        a.as_ref().expect("the first cylinder"),
        b.as_ref().expect("the second cylinder"),
    );
    let progress = ffi::message::Message_ProgressRange_new();
    common.pin_mut().Build(&progress);
    assert!(common.IsDone(), "the cylinders intersect");
    ffi::topo_ds::TopoDS_Shape_to_owned(common.pin_mut().Shape())
}

#[test]
fn adaptive_integration_measures_a_near_tangent_bicylinder() {
    let shape = bicylinder(5.0, 4.99);
    let shape = shape.as_ref().expect("the intersection");

    let mut volume = ffi::g_prop::GProps_new();
    let volume_error = ffi::b_rep_g_prop::BRepGProp::VolumePropertiesEps(
        shape,
        volume.pin_mut(),
        1e-5,
        false,
        false,
    );
    assert!(volume_error >= 0.0, "the integration converged: {volume_error}");
    // 4 ∫ sqrt(r1² - z²) sqrt(r2² - z²) dz over [-r2, r2].
    let expected_volume = 664.660_880_726_467_4;
    assert!(
        (volume.Mass() - expected_volume).abs() < 1e-5,
        "expected {expected_volume}, got {}",
        volume.Mass()
    );

    let mut area = ffi::g_prop::GProps_new();
    let area_error =
        ffi::b_rep_g_prop::BRepGProp::SurfacePropertiesEps(shape, area.pin_mut(), 1e-5, false);
    assert!(area_error >= 0.0, "the integration converged: {area_error}");
    assert!(
        (area.Mass() - 399.198_641_460_3).abs() < 1e-4,
        "expected 399.1986414603, got {}",
        area.Mass()
    );
}

#[test]
fn gauss_kronrod_with_spans_measures_the_bicylinder_too() {
    let shape = bicylinder(5.0, 4.99);
    let shape = shape.as_ref().expect("the intersection");

    let mut props = ffi::g_prop::GProps_new();
    let error = ffi::b_rep_g_prop::BRepGProp::VolumePropertiesGKProps(
        shape,
        props.pin_mut(),
        1e-6,
        false,
        true,
        false,
        false,
        false,
    );
    assert!(error >= 0.0, "the integration converged: {error}");
    assert!(
        (props.Mass() - 664.660_880_726_467_4).abs() < 1e-6,
        "expected 664.6608807264674, got {}",
        props.Mass()
    );
}

#[test]
fn the_fixed_order_call_is_the_one_that_needs_the_adaptive_fix() {
    let shape = bicylinder(5.0, 4.99);
    let shape = shape.as_ref().expect("the intersection");

    let mut fixed = ffi::g_prop::GProps_new();
    ffi::b_rep_g_prop::BRepGProp::VolumeProperties(shape, fixed.pin_mut(), false, false, false);
    assert!(
        (fixed.Mass() - 664.660_880_726_467_4).abs() > 0.1,
        "the fixed-order rule is expected to be visibly wrong here; if it is not, \
         the adaptive overload should be re-checked against it"
    );
}
