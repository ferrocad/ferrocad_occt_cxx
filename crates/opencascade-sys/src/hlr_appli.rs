pub use inner::*;

// Desktop-only: the wasm kernel ships no `TKHLR`. `lib.rs` gates the module and
// `build.rs` only adds this bridge to the desktop build.
#[cxx::bridge]
mod inner {
    #[repr(u32)]
    #[derive(Debug)]
    pub enum HLRBRep_TypeOfResultingEdge {
        HLRBRep_Undefined,
        HLRBRep_IsoLine,
        HLRBRep_OutLine,
        HLRBRep_Rg1Line,
        HLRBRep_RgNLine,
        HLRBRep_Sharp,
    }

    unsafe extern "C++" {
        include!("opencascade-sys/include/hlr_appli.hxx");

        type TopoDS_Shape = crate::topo_ds::TopoDS_Shape;
        type HLRBRep_TypeOfResultingEdge;

        type HLRAppli_ReflectLines;
        #[cxx_name = "construct_hlr_appli"]
        pub fn HLRAppli_ReflectLines_new(shape: &TopoDS_Shape) -> UniquePtr<HLRAppli_ReflectLines>;
        pub fn SetAxes(
            self: Pin<&mut HLRAppli_ReflectLines>,
            nx: f64,
            ny: f64,
            nz: f64,
            x_at: f64,
            y_at: f64,
            z_at: f64,
            x_up: f64,
            y_up: f64,
            z_up: f64,
        );
        pub fn Perform(self: Pin<&mut HLRAppli_ReflectLines>);
        #[cxx_name = "hlr_get_result"]
        pub fn GetResult(reflect: &HLRAppli_ReflectLines) -> UniquePtr<TopoDS_Shape>;
        #[cxx_name = "hlr_get_compound_of_3d_edges"]
        pub fn GetCompoundOf3dEdges(
            reflect: &HLRAppli_ReflectLines,
            kind: HLRBRep_TypeOfResultingEdge,
            visible: bool,
            in_3d: bool,
        ) -> UniquePtr<TopoDS_Shape>;
    }
}
