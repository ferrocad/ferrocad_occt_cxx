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

#[test]
fn drafting_a_cylindrical_wall_tilts_it_through_the_checked_path() {
    // `BRepOffsetAPI_DraftAngle` adds one face at a time and both `Add` and
    // `Build` can raise; the checked wrapper does the loop under the guard and
    // validates the result. A cylinder wall drafted against the z = 0 plane
    // becomes a cone, so the volume must drop.
    let axis_origin = ffi::gp::new_point(0.0, 0.0, 0.0);
    let axis_dir = ffi::gp::gp_Dir_new(0.0, 0.0, 1.0);
    let axis = ffi::gp::gp_Ax2_new(&axis_origin, &axis_dir);
    let mut cylinder =
        ffi::b_rep_prim_api::BRepPrimAPI_MakeCylinder_new(&axis, 5.0, 10.0).expect("a cylinder");
    let solid = ffi::b_rep_prim_api::BRepPrimAPI_MakeCylinder_shape(cylinder.pin_mut())
        .expect("a cylinder shape");

    let mut faces = ffi::top_exp::TopExp_Explorer_new(
        &solid,
        ffi::top_abs::TopAbs_ShapeEnum::TopAbs_FACE,
    );
    let mut wall = ffi::top_tools::new_list_of_shape();
    let mut found = false;
    while faces.More() {
        let face = ffi::topo_ds::TopoDS::Face(faces.Current());
        let surface = ffi::b_rep::BRep_Tool_Surface(face);
        if let Some(surface) = surface.as_ref() {
            if ffi::standard::type_name(ffi::geom::DynamicType(surface))
                == "Geom_CylindricalSurface"
            {
                let _ = wall.pin_mut().Append(ffi::topo_ds::cast_face_to_shape(face));
                found = true;
                break;
            }
        }
        faces.pin_mut().Next();
    }
    assert!(found, "the cylinder has a lateral face");

    let origin = ffi::gp::new_point(0.0, 0.0, 0.0);
    let neutral = ffi::gp::gp_Pln_new(&origin, &axis_dir);
    let progress = ffi::message::Message_ProgressRange_new();
    let drafted = ffi::b_rep_offset_api::BRepOffsetAPI_DraftAngle_build_shape(
        &solid, &wall, &axis_dir, 0.1, &neutral, &progress,
    )
    .expect("a drafted cylinder");
    assert!(!drafted.IsNull());

    let mut before = ffi::g_prop::GProps_new();
    ffi::b_rep_g_prop::BRepGProp::VolumeProperties(&solid, before.pin_mut(), false, false, false);
    let mut after = ffi::g_prop::GProps_new();
    ffi::b_rep_g_prop::BRepGProp::VolumeProperties(&drafted, after.pin_mut(), false, false, false);
    assert!(after.Mass() < before.Mass(), "the draft narrows the cylinder");
    assert!(ffi::b_rep_check::BRepCheck_Analyzer_new(&drafted, true).IsValid());
}

fn square_wire_at_z(z: f64) -> cxx::UniquePtr<ffi::topo_ds::TopoDS_Wire> {
    let corners = [
        ffi::gp::new_point(0.0, 0.0, z),
        ffi::gp::new_point(10.0, 0.0, z),
        ffi::gp::new_point(10.0, 10.0, z),
        ffi::gp::new_point(0.0, 10.0, z),
    ];
    let mut wire = ffi::b_rep_builder_api::BRepBuilderAPI_MakeWire_new();
    for index in 0..4 {
        let (u, v) = (&corners[index], &corners[(index + 1) % 4]);
        let mut edge = ffi::b_rep_builder_api::BRepBuilderAPI_MakeEdge_gp_Pnt_gp_Pnt(u, v);
        wire.pin_mut().add_edge(edge.pin_mut().Edge());
    }
    assert!(wire.IsDone(), "a square wire");
    ffi::topo_ds::TopoDS_Wire_to_owned(wire.pin_mut().Wire())
}

#[test]
fn a_ruled_thru_sections_loft_reports_status_and_keeps_input_immutable() {
    let start = square_wire_at_z(0.0);
    let end = square_wire_at_z(10.0);

    let mut loft = ffi::b_rep_offset_api::BRepOffsetAPI_ThruSections_new_ruled(true, true, 1e-6);
    loft.pin_mut().SetMutableInput(false);
    assert!(!loft.IsMutableInput(), "mutable input is disabled");
    loft.pin_mut().CheckCompatibility(false);
    loft.pin_mut().AddWire(&start);
    loft.pin_mut().AddWire(&end);

    let progress = ffi::message::Message_ProgressRange_new();
    ffi::b_rep_offset_api::BRepOffsetAPI_ThruSections_build(loft.pin_mut(), &progress)
        .expect("a ruled loft");
    assert!(loft.IsDone(), "the loft is done");
    assert_eq!(
        ffi::b_rep_offset_api::BRepOffsetAPI_ThruSections_status(&loft),
        0,
        "the loft status is Done"
    );

    let shape = loft.pin_mut().Shape();
    assert!(!shape.IsNull(), "the loft produced a shape");
    let mut props = ffi::g_prop::GProps_new();
    ffi::b_rep_g_prop::BRepGProp::VolumeProperties(shape, props.pin_mut(), false, false, false);
    assert!((props.Mass() - 1000.0).abs() < 1e-6, "loft volume {}", props.Mass());
}

#[test]
fn a_loft_to_an_apex_adds_a_vertex() {
    // Upstream `makeLoft` accepts a vertex as a section; `AddVertex` is the
    // primitive that makes a cone-like apex possible.
    let point = |x: f64, y: f64| ffi::gp::new_point(x, y, 0.0);
    let (a, b, c) = (point(0.0, 0.0), point(10.0, 0.0), point(0.0, 10.0));
    let mut wire = ffi::b_rep_builder_api::BRepBuilderAPI_MakeWire_new();
    for (u, v) in [(&a, &b), (&b, &c), (&c, &a)] {
        let mut edge = ffi::b_rep_builder_api::BRepBuilderAPI_MakeEdge_gp_Pnt_gp_Pnt(u, v);
        wire.pin_mut().add_edge(edge.pin_mut().Edge());
    }
    assert!(wire.IsDone(), "a triangle wire");

    let apex_point = ffi::gp::new_point(2.0, 3.0, 20.0);
    let mut make_vertex = ffi::b_rep_builder_api::BRepBuilderAPI_MakeVertex_gp_Pnt(&apex_point);
    let apex = ffi::topo_ds::TopoDS_Vertex_to_owned(make_vertex.pin_mut().Vertex());

    let mut loft = ffi::b_rep_offset_api::BRepOffsetAPI_ThruSections_new(true);
    loft.pin_mut().AddWire(wire.pin_mut().Wire());
    loft.pin_mut().AddVertex(apex.as_ref().expect("the apex"));
    let progress = ffi::message::Message_ProgressRange_new();
    let shape = ffi::b_rep_offset_api::BRepOffsetAPI_ThruSections_build_shape(
        loft.pin_mut(),
        &progress,
    )
    .expect("a pyramid");

    let mut props = ffi::g_prop::GProps_new();
    ffi::b_rep_g_prop::BRepGProp::VolumeProperties(&shape, props.pin_mut(), false, false, false);
    // base 50, height 20 => 50 * 20 / 3
    assert!(
        (props.Mass() - 1000.0 / 3.0).abs() < 1e-6,
        "pyramid volume {}",
        props.Mass()
    );
}
