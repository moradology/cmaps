use cmaps::{ColorFormula, ColormapName};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Look up a colormap and a color for byte value 200.
    let lut = "viridis".parse::<ColormapName>()?.lut();
    let [r, g, b] = lut.rgb[200];
    println!("viridis[200] = #{r:02x}{g:02x}{b:02x}");

    // Apply a rio-color formula to that pixel.
    let formula = ColorFormula::parse("Gamma RGB 1.5 Sigmoidal RGB 10 0.35 Saturation 1.2")?;
    let (r, g, b) = formula.apply_rgb(r, g, b);
    println!("graded      = #{r:02x}{g:02x}{b:02x}");
    Ok(())
}
