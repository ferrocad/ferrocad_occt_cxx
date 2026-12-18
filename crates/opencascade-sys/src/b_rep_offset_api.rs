pub use inner::*;

#[cxx::bridge]
mod inner {
    #[derive(Debug)]
    #[repr(u32)]
    pub enum BRepOffset_Mode {
        BRepOffset_Skin,
        BRepOffset_Pipe,
        BRepOffset_RectoVerso,
    }

    #[derive(Debug)]
    #[repr(u32)]
    pub enum BRepBuilderAPI_TransitionMode {
        BRepBuilderAPI_Transformed,
        BRepBuilderAPI_RightCorner,
        BRepBuilderAPI_RoundCorner,
    }

    unsafe extern "C++" {
        include!("opencascade-sys/include/b_rep_offset_api.hxx");

        type TopoDS_Shape = crate::topo_ds::TopoDS_Shape;
        type TopoDS_Face = crate::topo_ds::TopoDS_Face;
        type TopoDS_Wire = crate::topo_ds::TopoDS_Wire;
        type TopoDS_Vertex = crate::topo_ds::TopoDS_Vertex;
        type gp_Dir = crate::gp::gp_Dir;
        type gp_Pln = crate::gp::gp_Pln;
        type GeomAbs_JoinType = crate::geom_abs::GeomAbs_JoinType;
        type TopTools_ListOfShape = crate::top_tools::TopTools_ListOfShape;
        type Message_ProgressRange = crate::message::Message_ProgressRange;
        type Handle_Law_Function = crate::law::Handle_Law_Function;
        type BRepAlgo_Image = crate::b_rep_algo::BRepAlgo_Image;

        type BRepOffset_Mode;
        type BRepBuilderAPI_TransitionMode;

        type BRepOffsetAPI_MakeOffset;
        #[cxx_name = "construct_unique"]
        pub fn BRepOffsetAPI_MakeOffset_new() -> UniquePtr<BRepOffsetAPI_MakeOffset>;
        #[cxx_name = "construct_unique"]
        pub fn BRepOffsetAPI_MakeOffset_face_new(
            face: &TopoDS_Face,
            join: GeomAbs_JoinType,
        ) -> UniquePtr<BRepOffsetAPI_MakeOffset>;
        #[cxx_name = "construct_unique"]
        pub fn BRepOffsetAPI_MakeOffset_wire_new(
            wire: &TopoDS_Wire,
            join: GeomAbs_JoinType,
        ) -> UniquePtr<BRepOffsetAPI_MakeOffset>;
        pub fn Init(self: Pin<&mut BRepOffsetAPI_MakeOffset>, join: GeomAbs_JoinType, open_result: bool);
        pub fn AddWire(self: Pin<&mut BRepOffsetAPI_MakeOffset>, wire: &TopoDS_Wire);
        pub fn Perform(self: Pin<&mut BRepOffsetAPI_MakeOffset>, offset: f64, alt: f64);
        pub fn Shape(self: Pin<&mut BRepOffsetAPI_MakeOffset>) -> &TopoDS_Shape;
        pub fn Build(self: Pin<&mut BRepOffsetAPI_MakeOffset>, progress: &Message_ProgressRange);
        pub fn IsDone(self: &BRepOffsetAPI_MakeOffset) -> bool;

        type BRepOffsetAPI_MakeThickSolid;
        #[cxx_name = "construct_unique"]
        pub fn BRepOffsetAPI_MakeThickSolid_new() -> UniquePtr<BRepOffsetAPI_MakeThickSolid>;
        #[allow(clippy::too_many_arguments)]
        pub fn MakeThickSolidByJoin(
            self: Pin<&mut BRepOffsetAPI_MakeThickSolid>,
            shape: &TopoDS_Shape,
            closing_faces: &TopTools_ListOfShape,
            offset: f64,
            tolerance: f64,
            offset_mode: BRepOffset_Mode,
            intersection: bool,
            self_intersection: bool,
            join_type: GeomAbs_JoinType,
            remove_intersecting_edges: bool,
            progress: &Message_ProgressRange,
        );
        pub fn Shape(self: Pin<&mut BRepOffsetAPI_MakeThickSolid>) -> &TopoDS_Shape;
        pub fn Build(
            self: Pin<&mut BRepOffsetAPI_MakeThickSolid>,
            progress: &Message_ProgressRange,
        );
        pub fn IsDone(self: &BRepOffsetAPI_MakeThickSolid) -> bool;

        type BRepOffsetAPI_MakePipe;
        #[cxx_name = "construct_unique"]
        pub fn BRepOffsetAPI_MakePipe_new(
            spine: &TopoDS_Wire,
            profile: &TopoDS_Shape,
        ) -> UniquePtr<BRepOffsetAPI_MakePipe>;
        pub fn Shape(self: Pin<&mut BRepOffsetAPI_MakePipe>) -> &TopoDS_Shape;
        pub fn IsDone(self: &BRepOffsetAPI_MakePipe) -> bool;

        type BRepOffsetAPI_MakePipeShell;
        #[cxx_name = "construct_unique"]
        pub fn BRepOffsetAPI_MakePipeShell_new(
            spine: &TopoDS_Wire,
        ) -> UniquePtr<BRepOffsetAPI_MakePipeShell>;
        pub fn SetMode(self: Pin<&mut BRepOffsetAPI_MakePipeShell>, is_frenet: bool);
        pub fn SetTransitionMode(
            self: Pin<&mut BRepOffsetAPI_MakePipeShell>,
            mode: BRepBuilderAPI_TransitionMode,
        );
        pub fn Add(
            self: Pin<&mut BRepOffsetAPI_MakePipeShell>,
            profile: &TopoDS_Shape,
            with_contact: bool,
            with_correction: bool,
        );
        pub fn IsReady(self: &BRepOffsetAPI_MakePipeShell) -> bool;
        pub fn BRepOffsetAPI_MakePipeShell_SetLaw(
            shell: Pin<&mut BRepOffsetAPI_MakePipeShell>,
            profile: &TopoDS_Shape,
            law: &Handle_Law_Function,
            with_contact: bool,
            with_correction: bool,
        );
        pub fn Build(self: Pin<&mut BRepOffsetAPI_MakePipeShell>, progress: &Message_ProgressRange);
        pub fn MakeSolid(self: Pin<&mut BRepOffsetAPI_MakePipeShell>) -> bool;
        pub fn Shape(self: Pin<&mut BRepOffsetAPI_MakePipeShell>) -> &TopoDS_Shape;

        type BRepOffsetAPI_ThruSections;
        #[cxx_name = "construct_unique"]
        pub fn BRepOffsetAPI_ThruSections_new(
            is_solid: bool,
        ) -> UniquePtr<BRepOffsetAPI_ThruSections>;
        #[cxx_name = "construct_unique"]
        pub fn BRepOffsetAPI_ThruSections_new_ruled(
            is_solid: bool,
            ruled: bool,
            pres3d: f64,
        ) -> UniquePtr<BRepOffsetAPI_ThruSections>;
        pub fn AddWire(self: Pin<&mut BRepOffsetAPI_ThruSections>, wire: &TopoDS_Wire);
        pub fn AddVertex(
            self: Pin<&mut BRepOffsetAPI_ThruSections>,
            vertex: &TopoDS_Vertex,
        );
        pub fn CheckCompatibility(self: Pin<&mut BRepOffsetAPI_ThruSections>, check: bool);
        pub fn SetSmoothing(self: Pin<&mut BRepOffsetAPI_ThruSections>, use_smoothing: bool);
        pub fn SetMaxDegree(self: Pin<&mut BRepOffsetAPI_ThruSections>, max_deg: i32);
        pub fn SetMutableInput(
            self: Pin<&mut BRepOffsetAPI_ThruSections>,
            is_mutable_input: bool,
        );
        pub fn IsMutableInput(self: &BRepOffsetAPI_ThruSections) -> bool;
        pub fn BRepOffsetAPI_ThruSections_status(
            op: &BRepOffsetAPI_ThruSections,
        ) -> i32;
        pub fn Shape(self: Pin<&mut BRepOffsetAPI_ThruSections>) -> &TopoDS_Shape;
        pub fn Build(self: Pin<&mut BRepOffsetAPI_ThruSections>, progress: &Message_ProgressRange);
        pub fn IsDone(self: &BRepOffsetAPI_ThruSections) -> bool;

        type BRepOffsetAPI_MakeOffsetShape;
        #[cxx_name = "construct_unique"]
        pub fn BRepOffsetAPI_MakeOffsetShape_new() -> UniquePtr<BRepOffsetAPI_MakeOffsetShape>;
        #[allow(clippy::too_many_arguments)]
        pub fn BRepOffsetAPI_MakeOffsetShape_PerformByJoin(
            shape: Pin<&mut BRepOffsetAPI_MakeOffsetShape>,
            source: &TopoDS_Shape,
            offset: f64,
            tolerance: f64,
            mode: BRepOffset_Mode,
            intersection: bool,
            self_intersection: bool,
            join: GeomAbs_JoinType,
        ) -> Result<()>;
        pub fn IsDone(self: &BRepOffsetAPI_MakeOffsetShape) -> bool;
        pub fn Shape(self: Pin<&mut BRepOffsetAPI_MakeOffsetShape>) -> &TopoDS_Shape;
        pub fn BRepOffsetAPI_MakeOffsetShape_OffsetEdgesFromShapes(
            shape: &BRepOffsetAPI_MakeOffsetShape,
        ) -> &BRepAlgo_Image;

        type BRepOffsetAPI_MakeEvolved;
        pub fn BRepOffsetAPI_MakeEvolved_new(
            spine: &TopoDS_Shape,
            profile: &TopoDS_Shape,
            join: GeomAbs_JoinType,
            axe_prof: bool,
            solid: bool,
            prof_on_spine: bool,
            tolerance: f64,
        ) -> UniquePtr<BRepOffsetAPI_MakeEvolved>;
        pub fn Shape(self: Pin<&mut BRepOffsetAPI_MakeEvolved>) -> &TopoDS_Shape;
        pub fn IsDone(self: &BRepOffsetAPI_MakeEvolved) -> bool;

        // Checked twins for the throwing `Perform`/`Build`/`MakeThickSolidByJoin`.
        pub fn BRepOffsetAPI_MakeOffset_perform(
            op: Pin<&mut BRepOffsetAPI_MakeOffset>,
            offset: f64,
            alt: f64,
        ) -> Result<()>;
        pub fn BRepOffsetAPI_MakeOffset_build(
            op: Pin<&mut BRepOffsetAPI_MakeOffset>,
            progress: &Message_ProgressRange,
        ) -> Result<()>;
        pub fn BRepOffsetAPI_MakePipeShell_build(
            op: Pin<&mut BRepOffsetAPI_MakePipeShell>,
            progress: &Message_ProgressRange,
        ) -> Result<()>;
        pub fn BRepOffsetAPI_ThruSections_build(
            op: Pin<&mut BRepOffsetAPI_ThruSections>,
            progress: &Message_ProgressRange,
        ) -> Result<()>;
        pub fn BRepOffsetAPI_MakeThickSolid_make_thick_solid_by_join(
            op: Pin<&mut BRepOffsetAPI_MakeThickSolid>,
            shape: &TopoDS_Shape,
            closing_faces: &TopTools_ListOfShape,
            offset: f64,
            tolerance: f64,
            mode: BRepOffset_Mode,
            intersection: bool,
            self_intersection: bool,
            join: GeomAbs_JoinType,
            remove_intersecting_edges: bool,
            progress: &Message_ProgressRange,
        ) -> Result<()>;

        // Checked builders that perform and validate in one call: `Result::Err`
        // covers a raise, a not-done build and a done build with a null
        // `Shape()` (an offset that collapses every shell is one case), so the
        // caller never inspects a split `(IsDone, Shape)` state.
        pub fn BRepOffsetAPI_MakeOffset_perform_shape(
            op: Pin<&mut BRepOffsetAPI_MakeOffset>,
            offset: f64,
            alt: f64,
        ) -> Result<UniquePtr<TopoDS_Shape>>;
        pub fn BRepOffsetAPI_ThruSections_build_shape(
            op: Pin<&mut BRepOffsetAPI_ThruSections>,
            progress: &Message_ProgressRange,
        ) -> Result<UniquePtr<TopoDS_Shape>>;
        #[allow(clippy::too_many_arguments)]
        pub fn BRepOffsetAPI_MakeThickSolid_make_thick_solid_by_join_shape(
            op: Pin<&mut BRepOffsetAPI_MakeThickSolid>,
            shape: &TopoDS_Shape,
            closing_faces: &TopTools_ListOfShape,
            offset: f64,
            tolerance: f64,
            mode: BRepOffset_Mode,
            intersection: bool,
            self_intersection: bool,
            join: GeomAbs_JoinType,
            remove_intersecting_edges: bool,
            progress: &Message_ProgressRange,
        ) -> Result<UniquePtr<TopoDS_Shape>>;
        #[allow(clippy::too_many_arguments)]
        pub fn BRepOffsetAPI_MakeOffsetShape_perform_by_join_shape(
            op: Pin<&mut BRepOffsetAPI_MakeOffsetShape>,
            source: &TopoDS_Shape,
            offset: f64,
            tolerance: f64,
            mode: BRepOffset_Mode,
            intersection: bool,
            self_intersection: bool,
            join: GeomAbs_JoinType,
        ) -> Result<UniquePtr<TopoDS_Shape>>;
        pub fn BRepOffsetAPI_MakePipeShell_shape(
            op: Pin<&mut BRepOffsetAPI_MakePipeShell>,
        ) -> Result<UniquePtr<TopoDS_Shape>>;
        pub fn BRepOffsetAPI_MakePipeShell_make_solid(
            op: Pin<&mut BRepOffsetAPI_MakePipeShell>,
        ) -> Result<bool>;
        pub fn BRepOffsetAPI_MakeEvolved_shape(
            op: Pin<&mut BRepOffsetAPI_MakeEvolved>,
        ) -> Result<UniquePtr<TopoDS_Shape>>;
        pub fn BRepOffsetAPI_DraftAngle_build_shape(
            shape: &TopoDS_Shape,
            faces: &TopTools_ListOfShape,
            direction: &gp_Dir,
            angle: f64,
            neutral: &gp_Pln,
            progress: &Message_ProgressRange,
        ) -> Result<UniquePtr<TopoDS_Shape>>;
    }
}
