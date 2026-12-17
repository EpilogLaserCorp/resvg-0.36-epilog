// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use std::fmt::{self, Display};
use std::io::Write;
use std::rc::Rc;

use crate::TreeWriting;
use usvg_parser::{AId, EId, Options};
use usvg_tree::*;
use xmlwriter::XmlWriter;

/// Checks that type has a default value.
trait IsDefault: Default {
    /// Checks that type has a default value.
    fn is_default(&self) -> bool;
}

impl<T: Default + PartialEq + Copy> IsDefault for T {
    #[inline]
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// XML writing options.
#[derive(Clone, Debug)]
pub struct XmlOptions {
    /// Used to add a custom prefix to each element ID during writing.
    pub id_prefix: Option<String>,

    /// Set the coordinates numeric precision.
    ///
    /// Smaller precision can lead to a malformed output in some cases.
    ///
    /// Default: 8
    pub coordinates_precision: u8,

    /// Set the transform values numeric precision.
    ///
    /// Smaller precision can lead to a malformed output in some cases.
    ///
    /// Default: 8
    pub transforms_precision: u8,

    /// `xmlwriter` options.
    pub writer_opts: xmlwriter::Options,
}

impl Default for XmlOptions {
    fn default() -> Self {
        Self {
            id_prefix: Default::default(),
            coordinates_precision: 8,
            transforms_precision: 8,
            writer_opts: Default::default(),
        }
    }
}

pub(crate) fn convert(tree: &Tree, opt: &XmlOptions) -> String {
    let mut xml = XmlWriter::new(opt.writer_opts);

    xml.start_svg_element(EId::Svg);
    xml.write_svg_attribute(AId::Width, &tree.size.width());
    xml.write_svg_attribute(AId::Height, &tree.size.height());
    xml.write_viewbox(&tree.view_box);
    xml.write_attribute("xmlns", "http://www.w3.org/2000/svg");
    if has_xlink(tree) {
        xml.write_attribute("xmlns:xlink", "http://www.w3.org/1999/xlink");
    }

    xml.start_svg_element(EId::Defs);
    conv_defs(tree, opt, &mut xml);
    xml.end_element();

    conv_elements(&tree.root, false, opt, &mut xml);

    xml.end_document()
}

fn conv_filters(tree: &Tree, opt: &XmlOptions, xml: &mut XmlWriter) {
    let mut filters = Vec::new();
    tree.filters(|filter| {
        if !filters.iter().any(|other| Rc::ptr_eq(&filter, other)) {
            filters.push(filter);
        }
    });

    let mut written_fe_image_nodes: Vec<String> = Vec::new();
    for filter in filters {
        for fe in &filter.primitives {
            if let filter::Kind::Image(ref img) = fe.kind {
                if let filter::ImageKind::Use(ref node) = img.data {
                    if !written_fe_image_nodes.iter().any(|id| id == &*node.id()) {
                        conv_element(node, false, opt, xml);
                        written_fe_image_nodes.push(node.id().to_string());
                    }
                }
            }
        }

        xml.start_svg_element(EId::Filter);
        xml.write_id_attribute(&filter.id, opt);
        xml.write_rect_attrs(filter.rect);
        xml.write_units(AId::FilterUnits, filter.units, Units::ObjectBoundingBox);
        xml.write_units(
            AId::PrimitiveUnits,
            filter.primitive_units,
            Units::UserSpaceOnUse,
        );

        for fe in &filter.primitives {
            match fe.kind {
                filter::Kind::DropShadow(ref shadow) => {
                    xml.start_svg_element(EId::FeDropShadow);
                    xml.write_filter_primitive_attrs(fe);
                    xml.write_filter_input(AId::In, &shadow.input);
                    xml.write_attribute_fmt(
                        AId::StdDeviation.to_str(),
                        format_args!("{} {}", shadow.std_dev_x.get(), shadow.std_dev_y.get()),
                    );
                    xml.write_svg_attribute(AId::Dx, &shadow.dx);
                    xml.write_svg_attribute(AId::Dy, &shadow.dy);
                    xml.write_color(AId::FloodColor, shadow.color);
                    xml.write_svg_attribute(AId::FloodOpacity, &shadow.opacity.get());
                    xml.write_svg_attribute(AId::Result, &fe.result);
                    xml.end_element();
                }
                filter::Kind::GaussianBlur(ref blur) => {
                    xml.start_svg_element(EId::FeGaussianBlur);
                    xml.write_filter_primitive_attrs(fe);
                    xml.write_filter_input(AId::In, &blur.input);
                    xml.write_attribute_fmt(
                        AId::StdDeviation.to_str(),
                        format_args!("{} {}", blur.std_dev_x.get(), blur.std_dev_y.get()),
                    );
                    xml.write_svg_attribute(AId::Result, &fe.result);
                    xml.end_element();
                }
                filter::Kind::Offset(ref offset) => {
                    xml.start_svg_element(EId::FeOffset);
                    xml.write_filter_primitive_attrs(fe);
                    xml.write_filter_input(AId::In, &offset.input);
                    xml.write_svg_attribute(AId::Dx, &offset.dx);
                    xml.write_svg_attribute(AId::Dy, &offset.dy);
                    xml.write_svg_attribute(AId::Result, &fe.result);
                    xml.end_element();
                }
                filter::Kind::Blend(ref blend) => {
                    xml.start_svg_element(EId::FeBlend);
                    xml.write_filter_primitive_attrs(fe);
                    xml.write_filter_input(AId::In, &blend.input1);
                    xml.write_filter_input(AId::In2, &blend.input2);
                    xml.write_svg_attribute(
                        AId::Mode,
                        match blend.mode {
                            BlendMode::Normal => "normal",
                            BlendMode::Multiply => "multiply",
                            BlendMode::Screen => "screen",
                            BlendMode::Overlay => "overlay",
                            BlendMode::Darken => "darken",
                            BlendMode::Lighten => "lighten",
                            BlendMode::ColorDodge => "color-dodge",
                            BlendMode::ColorBurn => "color-burn",
                            BlendMode::HardLight => "hard-light",
                            BlendMode::SoftLight => "soft-light",
                            BlendMode::Difference => "difference",
                            BlendMode::Exclusion => "exclusion",
                            BlendMode::Hue => "hue",
                            BlendMode::Saturation => "saturation",
                            BlendMode::Color => "color",
                            BlendMode::Luminosity => "luminosity",
                        },
                    );
                    xml.write_svg_attribute(AId::Result, &fe.result);
                    xml.end_element();
                }
                filter::Kind::Flood(ref flood) => {
                    xml.start_svg_element(EId::FeFlood);
                    xml.write_filter_primitive_attrs(fe);
                    xml.write_color(AId::FloodColor, flood.color);
                    xml.write_svg_attribute(AId::FloodOpacity, &flood.opacity.get());
                    xml.write_svg_attribute(AId::Result, &fe.result);
                    xml.end_element();
                }
                filter::Kind::Composite(ref composite) => {
                    xml.start_svg_element(EId::FeComposite);
                    xml.write_filter_primitive_attrs(fe);
                    xml.write_filter_input(AId::In, &composite.input1);
                    xml.write_filter_input(AId::In2, &composite.input2);
                    xml.write_svg_attribute(
                        AId::Operator,
                        match composite.operator {
                            filter::CompositeOperator::Over => "over",
                            filter::CompositeOperator::In => "in",
                            filter::CompositeOperator::Out => "out",
                            filter::CompositeOperator::Atop => "atop",
                            filter::CompositeOperator::Xor => "xor",
                            filter::CompositeOperator::Arithmetic { .. } => "arithmetic",
                        },
                    );

                    if let filter::CompositeOperator::Arithmetic { k1, k2, k3, k4 } =
                        composite.operator
                    {
                        xml.write_svg_attribute(AId::K1, &k1);
                        xml.write_svg_attribute(AId::K2, &k2);
                        xml.write_svg_attribute(AId::K3, &k3);
                        xml.write_svg_attribute(AId::K4, &k4);
                    }

                    xml.write_svg_attribute(AId::Result, &fe.result);
                    xml.end_element();
                }
                filter::Kind::Merge(ref merge) => {
                    xml.start_svg_element(EId::FeMerge);
                    xml.write_filter_primitive_attrs(fe);
                    xml.write_svg_attribute(AId::Result, &fe.result);
                    for input in &merge.inputs {
                        xml.start_svg_element(EId::FeMergeNode);
                        xml.write_filter_input(AId::In, input);
                        xml.end_element();
                    }

                    xml.end_element();
                }
                filter::Kind::Tile(ref tile) => {
                    xml.start_svg_element(EId::FeTile);
                    xml.write_filter_primitive_attrs(fe);
                    xml.write_filter_input(AId::In, &tile.input);
                    xml.write_svg_attribute(AId::Result, &fe.result);
                    xml.end_element();
                }
                filter::Kind::Image(ref img) => {
                    xml.start_svg_element(EId::FeImage);
                    xml.write_filter_primitive_attrs(fe);
                    xml.write_aspect(img.aspect);
                    match img.rendering_mode {
                        ImageRendering::OptimizeQuality => {
                            xml.write_svg_attribute(AId::ImageRendering, "optimizeQuality");
                        }
                        ImageRendering::OptimizeSpeed => {
                            xml.write_svg_attribute(AId::ImageRendering, "optimizeSpeed");
                        }
                        ImageRendering::Smooth => {
                            xml.write_attribute(AId::Style.to_str(), "image-rendering:smooth");
                        }
                        ImageRendering::HighQuality => {
                            xml.write_attribute(
                                AId::Style.to_str(),
                                "image-rendering:high-quality",
                            );
                        }
                        ImageRendering::CrispEdges => {
                            xml.write_attribute(AId::Style.to_str(), "image-rendering:crisp-edges");
                        }
                        ImageRendering::Pixelated => {
                            xml.write_attribute(AId::Style.to_str(), "image-rendering:pixelated");
                        }
                    }
                    match img.data {
                        filter::ImageKind::Image(ref kind) => {
                            xml.write_image_data(kind);
                        }
                        filter::ImageKind::Use(ref node) => {
                            xml.write_href("xlink:href", &node.id(), opt);
                        }
                    }

                    xml.write_svg_attribute(AId::Result, &fe.result);
                    xml.end_element();
                }
                filter::Kind::ComponentTransfer(ref transfer) => {
                    xml.start_svg_element(EId::FeComponentTransfer);
                    xml.write_filter_primitive_attrs(fe);
                    xml.write_filter_input(AId::In, &transfer.input);
                    xml.write_svg_attribute(AId::Result, &fe.result);

                    xml.write_filter_transfer_function(EId::FeFuncR, &transfer.func_r);
                    xml.write_filter_transfer_function(EId::FeFuncG, &transfer.func_g);
                    xml.write_filter_transfer_function(EId::FeFuncB, &transfer.func_b);
                    xml.write_filter_transfer_function(EId::FeFuncA, &transfer.func_a);

                    xml.end_element();
                }
                filter::Kind::ColorMatrix(ref matrix) => {
                    xml.start_svg_element(EId::FeColorMatrix);
                    xml.write_filter_primitive_attrs(fe);
                    xml.write_filter_input(AId::In, &matrix.input);
                    xml.write_svg_attribute(AId::Result, &fe.result);

                    match matrix.kind {
                        filter::ColorMatrixKind::Matrix(ref values) => {
                            xml.write_svg_attribute(AId::Type, "matrix");
                            xml.write_numbers(AId::Values, values);
                        }
                        filter::ColorMatrixKind::Saturate(value) => {
                            xml.write_svg_attribute(AId::Type, "saturate");
                            xml.write_svg_attribute(AId::Values, &value.get());
                        }
                        filter::ColorMatrixKind::HueRotate(angle) => {
                            xml.write_svg_attribute(AId::Type, "hueRotate");
                            xml.write_svg_attribute(AId::Values, &angle);
                        }
                        filter::ColorMatrixKind::LuminanceToAlpha => {
                            xml.write_svg_attribute(AId::Type, "luminanceToAlpha");
                        }
                    }

                    xml.end_element();
                }
                filter::Kind::ConvolveMatrix(ref matrix) => {
                    xml.start_svg_element(EId::FeConvolveMatrix);
                    xml.write_filter_primitive_attrs(fe);
                    xml.write_filter_input(AId::In, &matrix.input);
                    xml.write_svg_attribute(AId::Result, &fe.result);

                    xml.write_attribute_fmt(
                        AId::Order.to_str(),
                        format_args!("{} {}", matrix.matrix.columns, matrix.matrix.rows),
                    );
                    xml.write_numbers(AId::KernelMatrix, &matrix.matrix.data);
                    xml.write_svg_attribute(AId::Divisor, &matrix.divisor.get());
                    xml.write_svg_attribute(AId::Bias, &matrix.bias);
                    xml.write_svg_attribute(AId::TargetX, &matrix.matrix.target_x);
                    xml.write_svg_attribute(AId::TargetY, &matrix.matrix.target_y);
                    xml.write_svg_attribute(
                        AId::EdgeMode,
                        match matrix.edge_mode {
                            filter::EdgeMode::None => "none",
                            filter::EdgeMode::Duplicate => "duplicate",
                            filter::EdgeMode::Wrap => "wrap",
                        },
                    );
                    xml.write_svg_attribute(
                        AId::PreserveAlpha,
                        if matrix.preserve_alpha {
                            "true"
                        } else {
                            "false"
                        },
                    );

                    xml.end_element();
                }
                filter::Kind::Morphology(ref morphology) => {
                    xml.start_svg_element(EId::FeMorphology);
                    xml.write_filter_primitive_attrs(fe);
                    xml.write_filter_input(AId::In, &morphology.input);
                    xml.write_svg_attribute(AId::Result, &fe.result);

                    xml.write_svg_attribute(
                        AId::Operator,
                        match morphology.operator {
                            filter::MorphologyOperator::Erode => "erode",
                            filter::MorphologyOperator::Dilate => "dilate",
                        },
                    );
                    xml.write_attribute_fmt(
                        AId::Radius.to_str(),
                        format_args!(
                            "{} {}",
                            morphology.radius_x.get(),
                            morphology.radius_y.get()
                        ),
                    );

                    xml.end_element();
                }
                filter::Kind::DisplacementMap(ref map) => {
                    xml.start_svg_element(EId::FeDisplacementMap);
                    xml.write_filter_primitive_attrs(fe);
                    xml.write_filter_input(AId::In, &map.input1);
                    xml.write_filter_input(AId::In2, &map.input2);
                    xml.write_svg_attribute(AId::Result, &fe.result);

                    xml.write_svg_attribute(AId::Scale, &map.scale);

                    let mut write_channel = |c, aid| {
                        xml.write_svg_attribute(
                            aid,
                            match c {
                                filter::ColorChannel::R => "R",
                                filter::ColorChannel::G => "G",
                                filter::ColorChannel::B => "B",
                                filter::ColorChannel::A => "A",
                            },
                        );
                    };
                    write_channel(map.x_channel_selector, AId::XChannelSelector);
                    write_channel(map.y_channel_selector, AId::YChannelSelector);

                    xml.end_element();
                }
                filter::Kind::Turbulence(ref turbulence) => {
                    xml.start_svg_element(EId::FeTurbulence);
                    xml.write_filter_primitive_attrs(fe);
                    xml.write_svg_attribute(AId::Result, &fe.result);

                    xml.write_attribute_fmt(
                        AId::BaseFrequency.to_str(),
                        format_args!(
                            "{} {}",
                            turbulence.base_frequency_x.get(),
                            turbulence.base_frequency_y.get()
                        ),
                    );
                    xml.write_svg_attribute(AId::NumOctaves, &turbulence.num_octaves);
                    xml.write_svg_attribute(AId::Seed, &turbulence.seed);
                    xml.write_svg_attribute(
                        AId::StitchTiles,
                        match turbulence.stitch_tiles {
                            true => "stitch",
                            false => "noStitch",
                        },
                    );
                    xml.write_svg_attribute(
                        AId::Type,
                        match turbulence.kind {
                            filter::TurbulenceKind::FractalNoise => "fractalNoise",
                            filter::TurbulenceKind::Turbulence => "turbulence",
                        },
                    );

                    xml.end_element();
                }
                filter::Kind::DiffuseLighting(ref light) => {
                    xml.start_svg_element(EId::FeDiffuseLighting);
                    xml.write_filter_primitive_attrs(fe);
                    xml.write_svg_attribute(AId::Result, &fe.result);

                    xml.write_svg_attribute(AId::SurfaceScale, &light.surface_scale);
                    xml.write_svg_attribute(AId::DiffuseConstant, &light.diffuse_constant);
                    xml.write_color(AId::LightingColor, light.lighting_color);
                    write_light_source(&light.light_source, xml);

                    xml.end_element();
                }
                filter::Kind::SpecularLighting(ref light) => {
                    xml.start_svg_element(EId::FeSpecularLighting);
                    xml.write_filter_primitive_attrs(fe);
                    xml.write_svg_attribute(AId::Result, &fe.result);

                    xml.write_svg_attribute(AId::SurfaceScale, &light.surface_scale);
                    xml.write_svg_attribute(AId::SpecularConstant, &light.specular_constant);
                    xml.write_svg_attribute(AId::SpecularExponent, &light.specular_exponent);
                    xml.write_color(AId::LightingColor, light.lighting_color);
                    write_light_source(&light.light_source, xml);

                    xml.end_element();
                }
            };
        }

        xml.end_element();
    }
}

fn conv_text_paths(tree: &Tree, opt: &XmlOptions, xml: &mut XmlWriter) {
    let mut text_paths = Vec::new();
    tree.text_paths(|path| {
        if !text_paths.iter().any(|other| Rc::ptr_eq(&path, other)) {
            text_paths.push(path);
        }
    });

    for path in text_paths {
        xml.start_svg_element(EId::Path);
        xml.write_id_attribute(&path.id, opt);
        xml.write_transform(AId::Transform, path.transform, opt);

        write_path_data(&path.path, opt, xml);

        xml.end_element();
    }
}

fn conv_defs(tree: &Tree, opt: &XmlOptions, xml: &mut XmlWriter) {
    let mut paint_servers: Vec<Paint> = Vec::new();
    tree.paint_servers(|paint| {
        if !paint_servers.contains(paint) {
            paint_servers.push(paint.clone());
        }
    });

    for paint in paint_servers {
        match paint {
            Paint::Color(_) => {}
            Paint::LinearGradient(lg) => {
                xml.start_svg_element(EId::LinearGradient);
                xml.write_id_attribute(&lg.id, opt);
                xml.write_svg_attribute(AId::X1, &lg.x1);
                xml.write_svg_attribute(AId::Y1, &lg.y1);
                xml.write_svg_attribute(AId::X2, &lg.x2);
                xml.write_svg_attribute(AId::Y2, &lg.y2);
                write_base_grad(&lg.base, xml, opt);
                xml.end_element();
            }
            Paint::RadialGradient(rg) => {
                xml.start_svg_element(EId::RadialGradient);
                xml.write_id_attribute(&rg.id, opt);
                xml.write_svg_attribute(AId::Cx, &rg.cx);
                xml.write_svg_attribute(AId::Cy, &rg.cy);
                xml.write_svg_attribute(AId::R, &rg.r.get());
                xml.write_svg_attribute(AId::Fx, &rg.fx);
                xml.write_svg_attribute(AId::Fy, &rg.fy);
                write_base_grad(&rg.base, xml, opt);
                xml.end_element();
            }
            Paint::Pattern(pattern) => {
                xml.start_svg_element(EId::Pattern);
                xml.write_id_attribute(&pattern.id, opt);
                xml.write_rect_attrs(pattern.rect);
                xml.write_units(AId::PatternUnits, pattern.units, Units::ObjectBoundingBox);
                xml.write_units(
                    AId::PatternContentUnits,
                    pattern.content_units,
                    Units::UserSpaceOnUse,
                );
                xml.write_transform(AId::PatternTransform, pattern.transform, opt);

                if let Some(ref vbox) = pattern.view_box {
                    xml.write_viewbox(vbox);
                }

                conv_elements(&pattern.root, false, opt, xml);

                xml.end_element();
            }
        }
    }

    conv_text_paths(tree, opt, xml);

    conv_filters(tree, opt, xml);

    let mut clip_paths = Vec::new();
    tree.clip_paths(|clip| {
        if !clip_paths.iter().any(|other| Rc::ptr_eq(&clip, other)) {
            clip_paths.push(clip);
        }
    });
    for clip in clip_paths {
        xml.start_svg_element(EId::ClipPath);
        xml.write_id_attribute(&clip.id, opt);
        xml.write_units(AId::ClipPathUnits, clip.units, Units::UserSpaceOnUse);
        xml.write_transform(AId::Transform, clip.transform, opt);

        if let Some(ref clip) = clip.clip_path {
            xml.write_func_iri(AId::ClipPath, &clip.id, opt);
        }

        conv_elements(&clip.root, true, opt, xml);

        xml.end_element();
    }

    let mut masks = Vec::new();
    tree.masks(|mask| {
        if !masks.iter().any(|other| Rc::ptr_eq(&mask, other)) {
            masks.push(mask);
        }
    });
    for mask in masks {
        xml.start_svg_element(EId::Mask);
        xml.write_id_attribute(&mask.id, opt);
        if mask.kind == MaskType::Alpha {
            xml.write_svg_attribute(AId::MaskType, "alpha");
        }
        xml.write_units(AId::MaskUnits, mask.units, Units::ObjectBoundingBox);
        xml.write_units(
            AId::MaskContentUnits,
            mask.content_units,
            Units::UserSpaceOnUse,
        );
        xml.write_rect_attrs(mask.rect);

        if let Some(ref mask) = mask.mask {
            xml.write_func_iri(AId::Mask, &mask.id, opt);
        }

        conv_elements(&mask.root, false, opt, xml);

        xml.end_element();
    }
}

fn conv_elements(parent: &Node, is_clip_path: bool, opt: &XmlOptions, xml: &mut XmlWriter) {
    for n in parent.children() {
        conv_element(&n, is_clip_path, opt, xml);
    }
}

fn conv_element(node: &Node, is_clip_path: bool, opt: &XmlOptions, xml: &mut XmlWriter) {
    match *node.borrow() {
        NodeKind::Path(ref p) => {
            write_path(p, is_clip_path, None, opt, xml);
        }
        NodeKind::Image(ref img) => {
            xml.start_svg_element(EId::Image);
            if !img.id.is_empty() {
                xml.write_id_attribute(&img.id, opt);
            }

            xml.write_rect_attrs(img.view_box.rect);
            if !img.view_box.aspect.is_default() {
                xml.write_aspect(img.view_box.aspect);
            }

            xml.write_visibility(img.visibility);

            match img.rendering_mode {
                ImageRendering::OptimizeQuality => {}
                ImageRendering::OptimizeSpeed => {
                    xml.write_svg_attribute(AId::ImageRendering, "optimizeSpeed");
                }
                ImageRendering::Smooth => {
                    xml.write_attribute(AId::Style.to_str(), "image-rendering:smooth");
                }
                ImageRendering::HighQuality => {
                    xml.write_attribute(AId::Style.to_str(), "image-rendering:high-quality");
                }
                ImageRendering::CrispEdges => {
                    xml.write_attribute(AId::Style.to_str(), "image-rendering:crisp-edges");
                }
                ImageRendering::Pixelated => {
                    xml.write_attribute(AId::Style.to_str(), "image-rendering:pixelated");
                }
            }

            xml.write_transform(AId::Transform, img.transform, opt);
            xml.write_image_data(&img.kind);

            xml.end_element();
        }
        NodeKind::Group(ref g) => {
            if is_clip_path {
                // ClipPath with a Group element is an `usvg` special case.
                // Group will contain a single Path element and we should set
                // `clip-path` on it.

                if let NodeKind::Path(ref path) = *node.first_child().unwrap().borrow() {
                    let mut path = path.clone();
                    path.transform = g.transform.pre_concat(path.transform);

                    let clip_id = g.clip_path.as_ref().map(|cp| cp.id.as_str());
                    write_path(&path, is_clip_path, clip_id, opt, xml);
                }

                return;
            }

            xml.start_svg_element(EId::G);
            if !g.id.is_empty() {
                xml.write_id_attribute(&g.id, opt);
            };

            if let Some(ref clip) = g.clip_path {
                xml.write_func_iri(AId::ClipPath, &clip.id, opt);
            }

            if let Some(ref mask) = g.mask {
                xml.write_func_iri(AId::Mask, &mask.id, opt);
            }

            if !g.filters.is_empty() {
                let prefix = opt.id_prefix.as_deref().unwrap_or_default();
                let ids: Vec<_> = g
                    .filters
                    .iter()
                    .map(|filter| format!("url(#{}{})", prefix, filter.id))
                    .collect();
                xml.write_svg_attribute(AId::Filter, &ids.join(" "));
            }

            if g.opacity != Opacity::ONE {
                xml.write_svg_attribute(AId::Opacity, &g.opacity.get());
            }

            xml.write_transform(AId::Transform, g.transform, opt);

            if g.blend_mode != BlendMode::Normal || g.isolate {
                let blend_mode = match g.blend_mode {
                    BlendMode::Normal => "normal",
                    BlendMode::Multiply => "multiply",
                    BlendMode::Screen => "screen",
                    BlendMode::Overlay => "overlay",
                    BlendMode::Darken => "darken",
                    BlendMode::Lighten => "lighten",
                    BlendMode::ColorDodge => "color-dodge",
                    BlendMode::ColorBurn => "color-burn",
                    BlendMode::HardLight => "hard-light",
                    BlendMode::SoftLight => "soft-light",
                    BlendMode::Difference => "difference",
                    BlendMode::Exclusion => "exclusion",
                    BlendMode::Hue => "hue",
                    BlendMode::Saturation => "saturation",
                    BlendMode::Color => "color",
                    BlendMode::Luminosity => "luminosity",
                };

                // For reasons unknown, `mix-blend-mode` and `isolation` must be written
                // as `style` attribute.
                let isolation = if g.isolate { "isolate" } else { "auto" };
                xml.write_attribute_fmt(
                    AId::Style.to_str(),
                    format_args!("mix-blend-mode:{};isolation:{}", blend_mode, isolation),
                );
            }

            conv_elements(node, false, opt, xml);

            xml.end_element();
        }
        NodeKind::Text(ref t) => {
            write_text_node(t, is_clip_path, None, opt, xml);
        }
    }
}

trait XmlWriterExt {
    fn start_svg_element(&mut self, id: EId);
    fn write_svg_attribute<V: Display + ?Sized>(&mut self, id: AId, value: &V);
    fn write_id_attribute(&mut self, value: &str, opt: &XmlOptions);
    fn write_color(&mut self, id: AId, color: Color);
    fn write_viewbox(&mut self, view_box: &ViewBox);
    fn write_aspect(&mut self, aspect: AspectRatio);
    fn write_units(&mut self, id: AId, units: Units, def: Units);
    fn write_transform(&mut self, id: AId, units: Transform, opt: &XmlOptions);
    fn write_visibility(&mut self, value: Visibility);
    fn write_func_iri(&mut self, aid: AId, id: &str, opt: &XmlOptions);
    fn write_func_href(&mut self, aid: AId, id: &str, opt: &XmlOptions);
    fn write_href(&mut self, name: &str, id: &str, opt: &XmlOptions);
    fn write_rect_attrs(&mut self, r: NonZeroRect);
    fn write_numbers(&mut self, aid: AId, list: &[f32]);
    fn write_image_data(&mut self, kind: &ImageKind);
    fn write_filter_input(&mut self, id: AId, input: &filter::Input);
    fn write_filter_primitive_attrs(&mut self, fe: &filter::Primitive);
    fn write_filter_transfer_function(&mut self, eid: EId, fe: &filter::TransferFunction);
}

impl XmlWriterExt for XmlWriter {
    #[inline(never)]
    fn start_svg_element(&mut self, id: EId) {
        self.start_element(id.to_str());
    }

    #[inline(never)]
    fn write_svg_attribute<V: Display + ?Sized>(&mut self, id: AId, value: &V) {
        self.write_attribute_raw(id.to_str(), |buf| write_escaped_attribute(buf, value))
    }

    #[inline(never)]
    fn write_id_attribute(&mut self, value: &str, opt: &XmlOptions) {
        debug_assert!(!value.is_empty());
        let prefix = opt.id_prefix.as_deref().unwrap_or_default();
        self.write_attribute_raw("id", |buf| {
            write_escaped_attribute(buf, prefix);
            write_escaped_attribute(buf, value);
        })
    }

    #[inline(never)]
    fn write_color(&mut self, id: AId, c: Color) {
        static CHARS: &[u8] = b"0123456789abcdef";

        #[inline]
        fn int2hex(n: u8) -> (u8, u8) {
            (CHARS[(n >> 4) as usize], CHARS[(n & 0xf) as usize])
        }

        let (r1, r2) = int2hex(c.red);
        let (g1, g2) = int2hex(c.green);
        let (b1, b2) = int2hex(c.blue);

        self.write_attribute_raw(id.to_str(), |buf| {
            buf.extend_from_slice(&[b'#', r1, r2, g1, g2, b1, b2])
        });
    }

    fn write_viewbox(&mut self, view_box: &ViewBox) {
        let r = view_box.rect;
        self.write_attribute_fmt(
            AId::ViewBox.to_str(),
            format_args!("{} {} {} {}", r.x(), r.y(), r.width(), r.height()),
        );

        if !view_box.aspect.is_default() {
            self.write_aspect(view_box.aspect);
        }
    }

    fn write_aspect(&mut self, aspect: AspectRatio) {
        let mut value = Vec::new();

        if aspect.defer {
            value.extend_from_slice(b"defer ");
        }

        let align = match aspect.align {
            Align::None => "none",
            Align::XMinYMin => "xMinYMin",
            Align::XMidYMin => "xMidYMin",
            Align::XMaxYMin => "xMaxYMin",
            Align::XMinYMid => "xMinYMid",
            Align::XMidYMid => "xMidYMid",
            Align::XMaxYMid => "xMaxYMid",
            Align::XMinYMax => "xMinYMax",
            Align::XMidYMax => "xMidYMax",
            Align::XMaxYMax => "xMaxYMax",
        };

        value.extend_from_slice(align.as_bytes());

        if aspect.slice {
            value.extend_from_slice(b" slice");
        }

        self.write_attribute_raw(AId::PreserveAspectRatio.to_str(), |buf| {
            buf.extend_from_slice(&value)
        });
    }

    fn write_units(&mut self, id: AId, units: Units, def: Units) {
        if units != def {
            self.write_attribute(
                id.to_str(),
                match units {
                    Units::UserSpaceOnUse => "userSpaceOnUse",
                    Units::ObjectBoundingBox => "objectBoundingBox",
                },
            );
        }
    }

    fn write_transform(&mut self, id: AId, ts: Transform, opt: &XmlOptions) {
        if !ts.is_default() {
            self.write_attribute_raw(id.to_str(), |buf| {
                buf.extend_from_slice(b"matrix(");
                write_num(ts.sx, buf, opt.transforms_precision);
                buf.push(b' ');
                write_num(ts.ky, buf, opt.transforms_precision);
                buf.push(b' ');
                write_num(ts.kx, buf, opt.transforms_precision);
                buf.push(b' ');
                write_num(ts.sy, buf, opt.transforms_precision);
                buf.push(b' ');
                write_num(ts.tx, buf, opt.transforms_precision);
                buf.push(b' ');
                write_num(ts.ty, buf, opt.transforms_precision);
                buf.extend_from_slice(b")");
            });
        }
    }

    fn write_visibility(&mut self, value: Visibility) {
        match value {
            Visibility::Visible => {}
            Visibility::Hidden => self.write_attribute(AId::Visibility.to_str(), "hidden"),
            Visibility::Collapse => self.write_attribute(AId::Visibility.to_str(), "collapse"),
        }
    }

    fn write_func_iri(&mut self, aid: AId, id: &str, opt: &XmlOptions) {
        let prefix = opt.id_prefix.as_deref().unwrap_or_default();
        self.write_attribute_raw(aid.to_str(), |buf| {
            buf.extend_from_slice(b"url(#");
            write_escaped_attribute(buf, prefix);
            write_escaped_attribute(buf, id);
            buf.push(b')');
        });
    }

    fn write_func_href(&mut self, aid: AId, id: &str, opt: &XmlOptions) {
        self.write_href(aid.to_str(), id, opt);
    }

    fn write_href(&mut self, name: &str, id: &str, opt: &XmlOptions) {
        let prefix = opt.id_prefix.as_deref().unwrap_or_default();
        self.write_attribute_raw(name, |buf| {
            buf.push(b'#');
            write_escaped_attribute(buf, prefix);
            write_escaped_attribute(buf, id);
        });
    }

    fn write_rect_attrs(&mut self, r: NonZeroRect) {
        self.write_svg_attribute(AId::X, &r.x());
        self.write_svg_attribute(AId::Y, &r.y());
        self.write_svg_attribute(AId::Width, &r.width());
        self.write_svg_attribute(AId::Height, &r.height());
    }

    fn write_numbers(&mut self, aid: AId, list: &[f32]) {
        self.write_attribute_raw(aid.to_str(), |buf| {
            for n in list {
                buf.write_fmt(format_args!("{} ", n)).unwrap();
            }

            if !list.is_empty() {
                buf.pop();
            }
        });
    }

    fn write_filter_input(&mut self, id: AId, input: &filter::Input) {
        self.write_svg_attribute(
            id,
            match input {
                filter::Input::SourceGraphic => "SourceGraphic",
                filter::Input::SourceAlpha => "SourceAlpha",
                filter::Input::Reference(ref s) => s,
            },
        );
    }

    fn write_filter_primitive_attrs(&mut self, fe: &filter::Primitive) {
        if let Some(n) = fe.x {
            self.write_svg_attribute(AId::X, &n);
        }
        if let Some(n) = fe.y {
            self.write_svg_attribute(AId::Y, &n);
        }
        if let Some(n) = fe.width {
            self.write_svg_attribute(AId::Width, &n);
        }
        if let Some(n) = fe.height {
            self.write_svg_attribute(AId::Height, &n);
        }

        self.write_attribute(
            AId::ColorInterpolationFilters.to_str(),
            match fe.color_interpolation {
                filter::ColorInterpolation::SRGB => "sRGB",
                filter::ColorInterpolation::LinearRGB => "linearRGB",
            },
        );
    }

    fn write_filter_transfer_function(&mut self, eid: EId, fe: &filter::TransferFunction) {
        self.start_svg_element(eid);

        match fe {
            filter::TransferFunction::Identity => {
                self.write_svg_attribute(AId::Type, "identity");
            }
            filter::TransferFunction::Table(ref values) => {
                self.write_svg_attribute(AId::Type, "table");
                self.write_numbers(AId::TableValues, values);
            }
            filter::TransferFunction::Discrete(ref values) => {
                self.write_svg_attribute(AId::Type, "discrete");
                self.write_numbers(AId::TableValues, values);
            }
            filter::TransferFunction::Linear { slope, intercept } => {
                self.write_svg_attribute(AId::Type, "linear");
                self.write_svg_attribute(AId::Slope, &slope);
                self.write_svg_attribute(AId::Intercept, &intercept);
            }
            filter::TransferFunction::Gamma {
                amplitude,
                exponent,
                offset,
            } => {
                self.write_svg_attribute(AId::Type, "gamma");
                self.write_svg_attribute(AId::Amplitude, &amplitude);
                self.write_svg_attribute(AId::Exponent, &exponent);
                self.write_svg_attribute(AId::Offset, &offset);
            }
        }

        self.end_element();
    }

    fn write_image_data(&mut self, kind: &usvg_tree::ImageKind) {
        let svg_string;
        let (mime, data) = match kind {
            usvg_tree::ImageKind::JPEG(ref data) => ("jpeg", data.as_slice()),
            usvg_tree::ImageKind::PNG(ref data) => ("png", data.as_slice()),
            usvg_tree::ImageKind::GIF(ref data) => ("gif", data.as_slice()),
            usvg_tree::ImageKind::SVG(ref tree) => {
                svg_string = tree.to_string(&XmlOptions::default());
                ("svg+xml", svg_string.as_bytes())
            }
        };

        self.write_attribute_raw("href", |buf| {
            buf.extend_from_slice(b"data:image/");
            buf.extend_from_slice(mime.as_bytes());
            buf.extend_from_slice(b";base64,");

            let mut enc =
                base64::write::EncoderWriter::new(buf, &base64::engine::general_purpose::STANDARD);
            enc.write_all(data).unwrap();
            enc.finish().unwrap();
        });
    }
}

/// Returns the escaped form of `c`, or `None` when `c` can be written literally into an attribute
/// value or a text node.
///
/// `xmlwriter` escapes only the quote it delimits attribute values with, and `<` in text nodes, so
/// everything else XML reserves — plus the whitespace that attribute-value normalization would
/// rewrite — has to be escaped here to keep the output parsable and unchanged when reparsed.
fn escaped_char(c: char) -> Option<&'static str> {
    match c {
        '&' => Some("&amp;"),
        '<' => Some("&lt;"),
        '>' => Some("&gt;"),
        '"' => Some("&quot;"),
        '\'' => Some("&apos;"),
        '\t' => Some("&#9;"),
        '\n' => Some("&#10;"),
        '\r' => Some("&#13;"),
        _ => None,
    }
}

/// Appends `s` to `buf` with every reserved character escaped, copying the runs between them in
/// bulk.
fn push_escaped(buf: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    let mut literal_start = 0;
    for (i, c) in s.char_indices() {
        if let Some(escaped) = escaped_char(c) {
            buf.extend_from_slice(&bytes[literal_start..i]);
            buf.extend_from_slice(escaped.as_bytes());
            literal_start = i + c.len_utf8();
        }
    }

    buf.extend_from_slice(&bytes[literal_start..]);
}

/// Escapes reserved characters while a value is being formatted, so escaping stays linear instead
/// of rewriting the buffer afterwards.
struct EscapingWriter<'a>(&'a mut Vec<u8>);

impl fmt::Write for EscapingWriter<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        push_escaped(self.0, s);
        Ok(())
    }
}

/// Appends `value` to an attribute value buffer with every reserved character escaped.
fn write_escaped_attribute<V: Display + ?Sized>(buf: &mut Vec<u8>, value: &V) {
    fmt::Write::write_fmt(&mut EscapingWriter(buf), format_args!("{}", value)).unwrap();
}

/// Returns `text` with every reserved character escaped.
fn escape_text(text: &str) -> String {
    let mut buf = Vec::with_capacity(text.len());
    push_escaped(&mut buf, text);
    // `push_escaped` only ever appends whole UTF-8 characters and ASCII escapes.
    String::from_utf8(buf).unwrap()
}

fn has_xlink(tree: &Tree) -> bool {
    for n in tree.root.descendants() {
        match *n.borrow() {
            NodeKind::Group(ref g) => {
                for filter in &g.filters {
                    if filter
                        .primitives
                        .iter()
                        .any(|p| matches!(p.kind, filter::Kind::Image(_)))
                    {
                        return true;
                    }
                }
            }
            NodeKind::Image(_) => {
                return true;
            }
            _ => {}
        }
    }

    false
}

fn write_base_grad(g: &BaseGradient, xml: &mut XmlWriter, opt: &XmlOptions) {
    xml.write_units(AId::GradientUnits, g.units, Units::ObjectBoundingBox);
    xml.write_transform(AId::GradientTransform, g.transform, opt);

    match g.spread_method {
        SpreadMethod::Pad => {}
        SpreadMethod::Reflect => xml.write_svg_attribute(AId::SpreadMethod, "reflect"),
        SpreadMethod::Repeat => xml.write_svg_attribute(AId::SpreadMethod, "repeat"),
    }

    for s in &g.stops {
        xml.start_svg_element(EId::Stop);
        xml.write_svg_attribute(AId::Offset, &s.offset.get());
        xml.write_color(AId::StopColor, s.color);
        if s.opacity != Opacity::ONE {
            xml.write_svg_attribute(AId::StopOpacity, &s.opacity.get());
        }

        xml.end_element();
    }
}

fn write_path(
    path: &Path,
    is_clip_path: bool,
    clip_path: Option<&str>,
    opt: &XmlOptions,
    xml: &mut XmlWriter,
) {
    xml.start_svg_element(EId::Path);
    if !path.id.is_empty() {
        xml.write_id_attribute(&path.id, opt);
    }

    write_fill(&path.fill, is_clip_path, opt, xml);
    write_stroke(&path.stroke, opt, xml);

    xml.write_visibility(path.visibility);

    if path.paint_order == PaintOrder::StrokeAndFill {
        xml.write_svg_attribute(AId::PaintOrder, "stroke");
    }

    match path.rendering_mode {
        ShapeRendering::OptimizeSpeed => {
            xml.write_svg_attribute(AId::ShapeRendering, "optimizeSpeed");
        }
        ShapeRendering::CrispEdges => xml.write_svg_attribute(AId::ShapeRendering, "crispEdges"),
        ShapeRendering::GeometricPrecision => {}
    }

    if let Some(id) = clip_path {
        xml.write_func_iri(AId::ClipPath, id, opt);
    }

    xml.write_transform(AId::Transform, path.transform, opt);

    write_path_data(&path.data, opt, xml);

    xml.end_element();
}

fn write_text_node(
    text: &Text,
    is_clip_path: bool,
    clip_path: Option<&str>,
    opt: &XmlOptions,
    xml: &mut XmlWriter,
) {
    // Write chunks.
    for chunk in &text.chunks {
        write_text_chunk(text, chunk, is_clip_path, clip_path, opt, xml);
    }
}

fn write_tspan(
    chunk: &TextChunk,
    span: &TextSpan,
    is_clip_path: bool,
    opt: &XmlOptions,
    xml: &mut XmlWriter,
) {
    let text = &chunk.text[span.start..span.end];

    xml.start_svg_element(EId::Tspan);

    // Get the defaults so we can compare them.
    let default_options = Options::default();

    // Write painting attributes.
    write_fill(&span.fill, is_clip_path, opt, xml);
    write_stroke(&span.stroke, opt, xml);
    xml.write_visibility(span.visibility);
    if span.paint_order == PaintOrder::StrokeAndFill {
        xml.write_svg_attribute(AId::PaintOrder, "stroke");
    }
    match span.alignment_baseline {
        AlignmentBaseline::Auto => {}
        AlignmentBaseline::Baseline => xml.write_svg_attribute(AId::AlignmentBaseline, "baseline"),
        AlignmentBaseline::BeforeEdge => {
            xml.write_svg_attribute(AId::AlignmentBaseline, "before-edge")
        }
        AlignmentBaseline::TextBeforeEdge => {
            xml.write_svg_attribute(AId::AlignmentBaseline, "text-before-edge")
        }
        AlignmentBaseline::Middle => xml.write_svg_attribute(AId::AlignmentBaseline, "middle"),
        AlignmentBaseline::Central => xml.write_svg_attribute(AId::AlignmentBaseline, "central"),
        AlignmentBaseline::AfterEdge => {
            xml.write_svg_attribute(AId::AlignmentBaseline, "after-edge")
        }
        AlignmentBaseline::TextAfterEdge => {
            xml.write_svg_attribute(AId::AlignmentBaseline, "text-after-edge")
        }
        AlignmentBaseline::Ideographic => {
            xml.write_svg_attribute(AId::AlignmentBaseline, "ideographic")
        }
        AlignmentBaseline::Alphabetic => {
            xml.write_svg_attribute(AId::AlignmentBaseline, "alphabetic")
        }
        AlignmentBaseline::Hanging => xml.write_svg_attribute(AId::AlignmentBaseline, "hanging"),
        AlignmentBaseline::Mathematical => {
            xml.write_svg_attribute(AId::AlignmentBaseline, "mathematical")
        }
    }
    match span.dominant_baseline {
        DominantBaseline::Auto => {}
        DominantBaseline::UseScript => xml.write_svg_attribute(AId::DominantBaseline, "use-script"),
        DominantBaseline::NoChange => xml.write_svg_attribute(AId::DominantBaseline, "no-change"),
        DominantBaseline::ResetSize => xml.write_svg_attribute(AId::DominantBaseline, "reset-size"),
        DominantBaseline::Ideographic => {
            xml.write_svg_attribute(AId::DominantBaseline, "ideographic")
        }
        DominantBaseline::Alphabetic => {
            xml.write_svg_attribute(AId::DominantBaseline, "alphabetic")
        }
        DominantBaseline::Hanging => xml.write_svg_attribute(AId::DominantBaseline, "hanging"),
        DominantBaseline::Mathematical => {
            xml.write_svg_attribute(AId::DominantBaseline, "mathematical")
        }
        DominantBaseline::Central => xml.write_svg_attribute(AId::DominantBaseline, "central"),
        DominantBaseline::Middle => xml.write_svg_attribute(AId::DominantBaseline, "middle"),
        DominantBaseline::TextAfterEdge => {
            xml.write_svg_attribute(AId::DominantBaseline, "text-after-edge")
        }
        DominantBaseline::TextBeforeEdge => {
            xml.write_svg_attribute(AId::DominantBaseline, "text-before-edge")
        }
    }

    // Write all font families (comma separated).
    xml.write_svg_attribute(
        AId::FontFamily,
        &span
            .font
            .families
            .iter()
            .filter(|&family| family != &default_options.font_family)
            .cloned()
            .collect::<Vec<_>>()
            .join(","),
    );

    if span.font_size != default_options.font_size {
        xml.write_svg_attribute(AId::FontSize, &span.font_size.get());
    }
    match span.font.stretch {
        FontStretch::UltraCondensed => xml.write_svg_attribute(AId::FontStretch, "ultra-condensed"),
        FontStretch::ExtraCondensed => xml.write_svg_attribute(AId::FontStretch, "ultra-condensed"),
        FontStretch::Condensed => xml.write_svg_attribute(AId::FontStretch, "condensed"),
        FontStretch::SemiCondensed => xml.write_svg_attribute(AId::FontStretch, "semi-condensed"),
        FontStretch::Normal => {}
        FontStretch::SemiExpanded => xml.write_svg_attribute(AId::FontStretch, "semi-expanded"),
        FontStretch::Expanded => xml.write_svg_attribute(AId::FontStretch, "expanded"),
        FontStretch::ExtraExpanded => xml.write_svg_attribute(AId::FontStretch, "extra-expanded"),
        FontStretch::UltraExpanded => xml.write_svg_attribute(AId::FontStretch, "ultra-expanded"),
    }
    match span.font.style {
        FontStyle::Normal => {}
        FontStyle::Italic => xml.write_svg_attribute(AId::FontStyle, "italic"),
        FontStyle::Oblique => xml.write_svg_attribute(AId::FontStyle, "oblique"),
    }
    if span.font.weight != 400 {
        // 400 is the default.
        xml.write_svg_attribute(AId::FontWeight, &span.font.weight);
    }
    match span.length_adjust {
        LengthAdjust::Spacing => {}
        LengthAdjust::SpacingAndGlyphs => {
            xml.write_svg_attribute(AId::LengthAdjust, "spacingAndGlyphs")
        }
    }
    if span.letter_spacing != 0. {
        // 0 is the default.
        xml.write_svg_attribute(AId::LetterSpacing, &span.letter_spacing);
    }
    match span.paint_order {
        PaintOrder::FillAndStroke => {}
        PaintOrder::StrokeAndFill => xml.write_svg_attribute(AId::LengthAdjust, "stroke"),
    }
    if span.small_caps {
        xml.write_svg_attribute(AId::FontVariant, "small-caps");
    }
    if let Some(text_length) = span.text_length {
        xml.write_svg_attribute(AId::TextLength, &text_length);
    }
    if span.word_spacing != 0. {
        // 0 is the default.
        xml.write_svg_attribute(AId::WordSpacing, &span.word_spacing);
    }

    // Write contents.
    xml.write_text(&escape_text(text));

    xml.end_element(); // End tspan element.
}

fn write_all_tspans(chunk: &TextChunk, is_clip_path: bool, opt: &XmlOptions, xml: &mut XmlWriter) {
    for span in &chunk.spans {
        write_tspan(chunk, span, is_clip_path, opt, xml);
    }
}

fn write_text_chunk(
    text: &Text,
    chunk: &TextChunk,
    is_clip_path: bool,
    clip_path: Option<&str>,
    opt: &XmlOptions,
    xml: &mut XmlWriter,
) {
    xml.start_svg_element(EId::Text);
    if !text.id.is_empty() {
        xml.write_id_attribute(&text.id, opt);
    }

    // Write position attributes for the chunk itself.
    if let Some(x) = chunk.x {
        xml.write_svg_attribute(AId::X, &x);
    }
    if let Some(y) = chunk.y {
        xml.write_svg_attribute(AId::Y, &y);
    }

    match text.rendering_mode {
        TextRendering::OptimizeSpeed => {
            xml.write_svg_attribute(AId::TextRendering, "optimizeSpeed");
        }
        TextRendering::OptimizeLegibility => {}
        TextRendering::GeometricPrecision => {
            xml.write_svg_attribute(AId::TextRendering, "geometricPrecision")
        }
    }

    if let Some(id) = clip_path {
        xml.write_func_iri(AId::ClipPath, id, opt);
    }

    xml.write_transform(AId::Transform, text.transform, opt);

    if text.rotate.iter().any(|r| *r != 0.) {
        xml.write_numbers(AId::Rotate, &text.rotate);
    }

    // The parser has already resolved whitespace, so the text must reparse as written: runs of
    // spaces kept, and no indentation inside the element.
    xml.write_attribute("xml:space", "preserve");
    xml.set_preserve_whitespaces(true);

    // Write all tspans.
    match chunk.text_flow {
        TextFlow::Linear => write_all_tspans(chunk, is_clip_path, opt, xml),
        TextFlow::Path(ref tp) => {
            // Wrap all spans inside of a textPath element
            xml.start_svg_element(EId::TextPath);
            xml.write_func_href(AId::Href, &tp.id, opt);
            write_all_tspans(chunk, is_clip_path, opt, xml);
            xml.end_element(); // End textPath element.
        }
    }

    xml.end_element(); // End text element.
    xml.set_preserve_whitespaces(false);
}

fn write_path_data(path: &tiny_skia_path::Path, opt: &XmlOptions, xml: &mut XmlWriter) {
    xml.write_attribute_raw("d", |buf| {
        use tiny_skia_path::PathSegment;

        for seg in path.segments() {
            match seg {
                PathSegment::MoveTo(p) => {
                    buf.extend_from_slice(b"M ");
                    write_num(p.x, buf, opt.coordinates_precision);
                    buf.push(b' ');
                    write_num(p.y, buf, opt.coordinates_precision);
                    buf.push(b' ');
                }
                PathSegment::LineTo(p) => {
                    buf.extend_from_slice(b"L ");
                    write_num(p.x, buf, opt.coordinates_precision);
                    buf.push(b' ');
                    write_num(p.y, buf, opt.coordinates_precision);
                    buf.push(b' ');
                }
                PathSegment::QuadTo(p1, p) => {
                    buf.extend_from_slice(b"Q ");
                    write_num(p1.x, buf, opt.coordinates_precision);
                    buf.push(b' ');
                    write_num(p1.y, buf, opt.coordinates_precision);
                    buf.push(b' ');
                    write_num(p.x, buf, opt.coordinates_precision);
                    buf.push(b' ');
                    write_num(p.y, buf, opt.coordinates_precision);
                    buf.push(b' ');
                }
                PathSegment::CubicTo(p1, p2, p) => {
                    buf.extend_from_slice(b"C ");
                    write_num(p1.x, buf, opt.coordinates_precision);
                    buf.push(b' ');
                    write_num(p1.y, buf, opt.coordinates_precision);
                    buf.push(b' ');
                    write_num(p2.x, buf, opt.coordinates_precision);
                    buf.push(b' ');
                    write_num(p2.y, buf, opt.coordinates_precision);
                    buf.push(b' ');
                    write_num(p.x, buf, opt.coordinates_precision);
                    buf.push(b' ');
                    write_num(p.y, buf, opt.coordinates_precision);
                    buf.push(b' ');
                }
                PathSegment::Close => {
                    buf.extend_from_slice(b"Z ");
                }
            }
        }

        buf.pop();
    });
}

fn write_fill(fill: &Option<Fill>, is_clip_path: bool, opt: &XmlOptions, xml: &mut XmlWriter) {
    if let Some(ref fill) = fill {
        write_paint(AId::Fill, &fill.paint, opt, xml);

        if fill.opacity != Opacity::ONE {
            xml.write_svg_attribute(AId::FillOpacity, &fill.opacity.get());
        }

        if !fill.rule.is_default() {
            let name = if is_clip_path {
                AId::ClipRule
            } else {
                AId::FillRule
            };

            xml.write_svg_attribute(name, "evenodd");
        }
    } else {
        xml.write_svg_attribute(AId::Fill, "none");
    }
}

fn write_stroke(stroke: &Option<Stroke>, opt: &XmlOptions, xml: &mut XmlWriter) {
    if let Some(ref stroke) = stroke {
        write_paint(AId::Stroke, &stroke.paint, opt, xml);

        if stroke.opacity != Opacity::ONE {
            xml.write_svg_attribute(AId::StrokeOpacity, &stroke.opacity.get());
        }

        if !stroke.dashoffset.approx_zero_ulps(4) {
            xml.write_svg_attribute(AId::StrokeDashoffset, &stroke.dashoffset)
        }

        if !stroke.miterlimit.is_default() {
            xml.write_svg_attribute(AId::StrokeMiterlimit, &stroke.miterlimit.get());
        }

        if stroke.width.get() != 1.0 {
            xml.write_svg_attribute(AId::StrokeWidth, &stroke.width.get());
        }

        match stroke.linecap {
            LineCap::Butt => {}
            LineCap::Round => xml.write_svg_attribute(AId::StrokeLinecap, "round"),
            LineCap::Square => xml.write_svg_attribute(AId::StrokeLinecap, "square"),
        }

        match stroke.linejoin {
            LineJoin::Miter => {}
            LineJoin::MiterClip => xml.write_svg_attribute(AId::StrokeLinejoin, "miter-clip"),
            LineJoin::Round => xml.write_svg_attribute(AId::StrokeLinejoin, "round"),
            LineJoin::Bevel => xml.write_svg_attribute(AId::StrokeLinejoin, "bevel"),
        }

        if let Some(ref array) = stroke.dasharray {
            xml.write_numbers(AId::StrokeDasharray, array);
        }
    } else {
        // Always set `stroke` to `none` to override the parent value.
        // In 99.9% of the cases it's redundant, but a group with `filter` with `StrokePaint`
        // will set `stroke`, which will interfere with children nodes.
        xml.write_svg_attribute(AId::Stroke, "none");
    }
}

fn write_paint(aid: AId, paint: &Paint, opt: &XmlOptions, xml: &mut XmlWriter) {
    match paint {
        Paint::Color(c) => xml.write_color(aid, *c),
        Paint::LinearGradient(ref lg) => xml.write_func_iri(aid, &lg.id, opt),
        Paint::RadialGradient(ref rg) => xml.write_func_iri(aid, &rg.id, opt),
        Paint::Pattern(ref patt) => xml.write_func_iri(aid, &patt.id, opt),
    }
}

fn write_light_source(light: &filter::LightSource, xml: &mut XmlWriter) {
    match light {
        filter::LightSource::DistantLight(ref light) => {
            xml.start_svg_element(EId::FeDistantLight);
            xml.write_svg_attribute(AId::Azimuth, &light.azimuth);
            xml.write_svg_attribute(AId::Elevation, &light.elevation);
        }
        filter::LightSource::PointLight(ref light) => {
            xml.start_svg_element(EId::FePointLight);
            xml.write_svg_attribute(AId::X, &light.x);
            xml.write_svg_attribute(AId::Y, &light.y);
            xml.write_svg_attribute(AId::Z, &light.z);
        }
        filter::LightSource::SpotLight(ref light) => {
            xml.start_svg_element(EId::FeSpotLight);
            xml.write_svg_attribute(AId::X, &light.x);
            xml.write_svg_attribute(AId::Y, &light.y);
            xml.write_svg_attribute(AId::Z, &light.z);
            xml.write_svg_attribute(AId::PointsAtX, &light.points_at_x);
            xml.write_svg_attribute(AId::PointsAtY, &light.points_at_y);
            xml.write_svg_attribute(AId::PointsAtZ, &light.points_at_z);
            xml.write_svg_attribute(AId::SpecularExponent, &light.specular_exponent);
            if let Some(ref n) = light.limiting_cone_angle {
                xml.write_svg_attribute(AId::LimitingConeAngle, n);
            }
        }
    }

    xml.end_element();
}

static POW_VEC: &[f32] = &[
    1.0,
    10.0,
    100.0,
    1_000.0,
    10_000.0,
    100_000.0,
    1_000_000.0,
    10_000_000.0,
    100_000_000.0,
    1_000_000_000.0,
    10_000_000_000.0,
    100_000_000_000.0,
    1_000_000_000_000.0,
];

fn write_num(num: f32, buf: &mut Vec<u8>, precision: u8) {
    // If number is an integer, it's faster to write it as i32.
    if num.fract().approx_zero_ulps(4) {
        write!(buf, "{}", num as i32).unwrap();
        return;
    }

    // Round numbers up to the specified precision to prevent writing
    // ugly numbers like 29.999999999999996.
    // It's not 100% correct, but differences are insignificant.
    //
    // Note that at least in Rust 1.64 the number formatting in debug and release modes
    // can be slightly different. So having a lower precision makes
    // our output and tests reproducible.
    let v = (num * POW_VEC[precision as usize]).round() / POW_VEC[precision as usize];

    write!(buf, "{}", v).unwrap();
}
