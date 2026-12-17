use cmaps::{ColorFormula, ColormapName, ColormapSpace, CustomColormap, Rescale};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Look up a colormap and a color for byte value 200.
    let lut = "viridis".parse::<ColormapName>()?.lut();
    let [r, g, b] = lut.rgb_at(200);
    println!("viridis[200] = #{r:02x}{g:02x}{b:02x}");

    // Apply a rio-color formula to that pixel.
    let formula: ColorFormula = "Gamma RGB 1.5 Sigmoidal RGB 10 0.35 Saturation 1.2".parse()?;
    let [r, g, b] = formula.apply([r, g, b]);
    println!("graded       = #{r:02x}{g:02x}{b:02x}");

    // A custom ramp over elevations in metres, looked up directly...
    let ramp = CustomColormap::linear(
        [(0.0, [0, 97, 71, 255]), (3000.0, [255, 255, 255, 255])],
        ColormapSpace::Oklab,
    )?;
    let [r, g, b, _] = ramp.color_at(1500.0);
    println!("ramp(1500 m) = #{r:02x}{g:02x}{b:02x}");

    // ...or a named colormap fed through an explicit rescale.
    let rescale = Rescale::new(0.0, 3000.0);
    let [r, g, b, _] = lut.rgba_at(rescale.to_index(1500.0));
    println!("viridis(1500 m) = #{r:02x}{g:02x}{b:02x}");
    Ok(())
}
