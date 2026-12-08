pub use inner::*;

#[cxx::bridge]
mod inner {
    unsafe extern "C++" {
        include!("opencascade-sys/include/b_rep_prim_api.hxx");

        // Constructors are checked: a `Standard_Failure` arrives as `Result::Err`
        // instead of terminating through cxx's `noexcept` shim. `*_shape` builds
        // the primitive, requires `IsDone()` and rejects a null result, because
        // OCCT can report a done build with a null `Shape()`.
        type gp_Pnt = crate::gp::gp_Pnt;
        type gp_Vec = crate::gp::gp_Vec;
        type gp_Ax1 = crate::gp::gp_Ax1;
        type gp_Ax2 = crate::gp::gp_Ax2;
        type TopoDS_Shape = crate::topo_ds::TopoDS_Shape;
        type Message_ProgressRange = crate::message::Message_ProgressRange;

        type BRepPrimAPI_MakePrism;
        #[cxx_name = "construct_unique_checked"]
        pub fn BRepPrimAPI_MakePrism_new(
            shape: &TopoDS_Shape,
            vec: &gp_Vec,
            copy: bool,
            canonize: bool,
        ) -> Result<UniquePtr<BRepPrimAPI_MakePrism>>;
        pub fn BRepPrimAPI_MakePrism_shape(
            op: Pin<&mut BRepPrimAPI_MakePrism>,
        ) -> Result<UniquePtr<TopoDS_Shape>>;
        pub fn IsDone(self: &BRepPrimAPI_MakePrism) -> bool;

        type BRepPrimAPI_MakeRevol;
        #[cxx_name = "construct_unique_checked"]
        pub fn BRepPrimAPI_MakeRevol_new(
            shape: &TopoDS_Shape,
            axis: &gp_Ax1,
            angle: f64,
            copy: bool,
        ) -> Result<UniquePtr<BRepPrimAPI_MakeRevol>>;
        pub fn BRepPrimAPI_MakeRevol_shape(
            op: Pin<&mut BRepPrimAPI_MakeRevol>,
        ) -> Result<UniquePtr<TopoDS_Shape>>;
        pub fn IsDone(self: &BRepPrimAPI_MakeRevol) -> bool;

        type BRepPrimAPI_MakeCylinder;
        #[cxx_name = "construct_unique_checked"]
        pub fn BRepPrimAPI_MakeCylinder_new(
            coord_system: &gp_Ax2,
            radius: f64,
            height: f64,
        ) -> Result<UniquePtr<BRepPrimAPI_MakeCylinder>>;
        pub fn BRepPrimAPI_MakeCylinder_angle(
            coord_system: &gp_Ax2,
            radius: f64,
            height: f64,
            angle: f64,
        ) -> Result<UniquePtr<BRepPrimAPI_MakeCylinder>>;
        pub fn BRepPrimAPI_MakeCylinder_shape(
            op: Pin<&mut BRepPrimAPI_MakeCylinder>,
        ) -> Result<UniquePtr<TopoDS_Shape>>;
        pub fn IsDone(self: &BRepPrimAPI_MakeCylinder) -> bool;

        type BRepPrimAPI_MakeBox;
        #[cxx_name = "construct_unique_checked"]
        pub fn BRepPrimAPI_MakeBox_new(
            point: &gp_Pnt,
            dx: f64,
            dy: f64,
            dz: f64,
        ) -> Result<UniquePtr<BRepPrimAPI_MakeBox>>;
        pub fn BRepPrimAPI_MakeBox_shape(
            op: Pin<&mut BRepPrimAPI_MakeBox>,
        ) -> Result<UniquePtr<TopoDS_Shape>>;
        pub fn IsDone(self: &BRepPrimAPI_MakeBox) -> bool;

        type BRepPrimAPI_MakeSphere;
        #[cxx_name = "construct_unique_checked"]
        pub fn BRepPrimAPI_MakeSphere_new(
            axis: &gp_Ax2,
            r: f64,
            angle_1: f64,
        ) -> Result<UniquePtr<BRepPrimAPI_MakeSphere>>;
        pub fn BRepPrimAPI_MakeSphere_full(
            axis: &gp_Ax2,
            r: f64,
            angle1: f64,
            angle2: f64,
            angle3: f64,
        ) -> Result<UniquePtr<BRepPrimAPI_MakeSphere>>;
        pub fn BRepPrimAPI_MakeSphere_shape(
            op: Pin<&mut BRepPrimAPI_MakeSphere>,
        ) -> Result<UniquePtr<TopoDS_Shape>>;
        pub fn IsDone(self: &BRepPrimAPI_MakeSphere) -> bool;

        type BRepPrimAPI_MakeCone;
        #[cxx_name = "construct_unique_checked"]
        pub fn BRepPrimAPI_MakeCone_new(
            axis: &gp_Ax2,
            r1: f64,
            r2: f64,
            h: f64,
            angle: f64,
        ) -> Result<UniquePtr<BRepPrimAPI_MakeCone>>;
        pub fn BRepPrimAPI_MakeCone_shape(
            op: Pin<&mut BRepPrimAPI_MakeCone>,
        ) -> Result<UniquePtr<TopoDS_Shape>>;
        pub fn IsDone(self: &BRepPrimAPI_MakeCone) -> bool;

        type BRepPrimAPI_MakeTorus;
        #[cxx_name = "construct_unique_checked"]
        pub fn BRepPrimAPI_MakeTorus_new(
            axis: &gp_Ax2,
            r1: f64,
            r2: f64,
            angle_1: f64,
            angle_2: f64,
            angle_3: f64,
        ) -> Result<UniquePtr<BRepPrimAPI_MakeTorus>>;
        pub fn BRepPrimAPI_MakeTorus_shape(
            op: Pin<&mut BRepPrimAPI_MakeTorus>,
        ) -> Result<UniquePtr<TopoDS_Shape>>;
        pub fn IsDone(self: &BRepPrimAPI_MakeTorus) -> bool;
    }
}
