pub use inner::*;

#[cxx::bridge]
mod inner {
    unsafe extern "C++" {
        include!("opencascade-sys/include/b_rep_g_prop.hxx");

        type TopoDS_Shape = crate::topo_ds::TopoDS_Shape;
        type TopoDS_Face = crate::topo_ds::TopoDS_Face;
        type gp_Pnt = crate::gp::gp_Pnt;
        type gp_Vec = crate::gp::gp_Vec;
        type GProp_GProps = crate::g_prop::GProp_GProps;

        type BRepGProp;
        #[Self = "BRepGProp"]
        fn LinearProperties(
            shape: &TopoDS_Shape,
            props: Pin<&mut GProp_GProps>,
            skip_shared: bool,
            use_triangulation: bool,
        );
        #[Self = "BRepGProp"]
        fn SurfaceProperties(
            shape: &TopoDS_Shape,
            props: Pin<&mut GProp_GProps>,
            skip_shared: bool,
            use_triangulation: bool,
        );
        // The adaptive Gauss overload, which shares the C++ name. Unlike the
        // fixed-order call above it integrates a face's trimming boundary to the
        // requested relative error, so a surface cut by a curve that turns
        // sharply (two near-tangent cylinders, say) gets the right area.
        #[Self = "BRepGProp"]
        #[cxx_name = "SurfaceProperties"]
        fn SurfacePropertiesEps(
            shape: &TopoDS_Shape,
            props: Pin<&mut GProp_GProps>,
            eps: f64,
            skip_shared: bool,
        ) -> f64;
        #[Self = "BRepGProp"]
        fn VolumeProperties(
            shape: &TopoDS_Shape,
            props: Pin<&mut GProp_GProps>,
            only_closed: bool,
            skip_shared: bool,
            use_triangulation: bool,
        );
        // The adaptive Gauss overload, returning the relative error it reached.
        #[Self = "BRepGProp"]
        #[cxx_name = "VolumeProperties"]
        fn VolumePropertiesEps(
            shape: &TopoDS_Shape,
            props: Pin<&mut GProp_GProps>,
            eps: f64,
            only_closed: bool,
            skip_shared: bool,
        ) -> f64;
        // The adaptive Gauss-Kronrod overload. `use_span` splits a B-spline
        // face at its knots before integrating, which the `Eps` overload above
        // does not do and which is what makes a swept B-spline solid come out
        // right. `cg_flag`/`i_flag` add the centre of mass and the inertia;
        // they are off by default because computing them is much slower.
        #[Self = "BRepGProp"]
        #[cxx_name = "VolumePropertiesGK"]
        fn VolumePropertiesGKProps(
            shape: &TopoDS_Shape,
            props: Pin<&mut GProp_GProps>,
            eps: f64,
            only_closed: bool,
            use_span: bool,
            cg_flag: bool,
            i_flag: bool,
            skip_shared: bool,
        ) -> f64;

        type BRepGProp_Face;
        #[cxx_name = "construct_unique"]
        fn BRepGProp_Face_new(face: &TopoDS_Face) -> UniquePtr<BRepGProp_Face>;
        fn Normal(
            self: &BRepGProp_Face,
            u: f64,
            v: f64,
            point: Pin<&mut gp_Pnt>,
            normal: Pin<&mut gp_Vec>,
        );
    }
}
