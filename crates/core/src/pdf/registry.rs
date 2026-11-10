use crate::{
    Capability, Fidelity, Format, OutputShape, Parameter, Registry, external::EngineManager,
};
impl Registry {
    pub fn with_pdfium(manager: &EngineManager) -> Self {
        let mut r = Self::default();
        if super::available(manager).is_err() {
            return r;
        }
        for target in [Format::Png, Format::Jpeg, Format::Tiff, Format::Txt] {
            r.capabilities.push(Capability{source:Format::Pdf,target,engine_id:"pdfium",required_deps:"Managed/PATH pdfium.dll (dynamic API load verified)",lossless_class:Fidelity::Lossy,metadata:"PDF raster/text extraction; original metadata not preserved",resource_class:"1 native PDF render; decoded pixel memory budget",animation:false,multipage:true,params:vec![Parameter{id:"dpi",min:36.,max:1200.,meaning:"PDF raster DPI; 72pt = 1 inch"},Parameter{id:"pages",min:1.,max:10000.,meaning:"Ordered 1-based pages/ranges; text concatenates selected pages"}],limitations:"Raster outputs form a verified page folder. Text extraction is not OCR; layout is not retained.",cost:4,output_shape:if target==Format::Txt{OutputShape::File}else{OutputShape::Directory}});
        }
        r
    }
    pub fn pdf_targets(&self) -> Vec<Format> {
        self.capabilities
            .iter()
            .filter(|c| c.source == Format::Pdf)
            .map(|c| c.target)
            .collect()
    }
}
