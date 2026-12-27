use quick_xml::events::Event;
use quick_xml::reader::Reader;

use super::types::ComicMetadata;

/// Parses ComicInfo.xml metadata if present inside the comic archive.
pub fn parse_comic_info_xml(xml_content: &str) -> ComicMetadata {
    let mut reader = Reader::from_str(xml_content);

    let mut metadata = ComicMetadata::default();
    let mut current_tag = String::new();
    let mut current_text = String::new();
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                current_tag.clear();
                current_tag.push_str(e.name().as_ref());
                current_tag.make_ascii_lowercase();
                current_text.clear();
            }
            Ok(Event::Text(ref e)) => {
                if !current_tag.is_empty() {
                    current_text.push_str(e);
                }
            }
            Ok(Event::GeneralRef(ref e)) => {
                if !current_tag.is_empty() {
                    let resolved = e
                        .resolve_char_ref()
                        .ok()
                        .flatten()
                        .map(|c| c.to_string())
                        .or_else(|| match e.as_ref() {
                            "amp" => Some("&".to_string()),
                            "lt" => Some("<".to_string()),
                            "gt" => Some(">".to_string()),
                            "quot" => Some("\"".to_string()),
                            "apos" => Some("'".to_string()),
                            _ => None,
                        });
                    if let Some(ch) = resolved {
                        current_text.push_str(&ch);
                    }
                }
            }
            Ok(Event::CData(ref e)) => {
                if !current_tag.is_empty() {
                    current_text.push_str(e);
                }
            }
            Ok(Event::End(_)) => {
                let text = current_text.trim().to_string();
                if !text.is_empty() && !current_tag.is_empty() {
                    assign_metadata_field(&mut metadata, &current_tag, text);
                }
                current_tag.clear();
                current_text.clear();
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    metadata
}

fn assign_metadata_field(metadata: &mut ComicMetadata, tag: &str, text: String) {
    match tag {
        "title" => metadata.title = Some(text),
        "series" => metadata.series = Some(text),
        "number" => metadata.number = Some(text),
        "summary" => metadata.summary = Some(text),
        "pagecount" => {
            if let Ok(count) = text.parse::<usize>() {
                metadata.page_count = count;
            }
        }
        "manga" => {
            let lower = text.to_ascii_lowercase();
            metadata.manga = lower.contains("yes") || lower.contains("righttoleft");
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_comic_info_xml_valid() {
        let xml = r#"<?xml version="1.0"?>
<ComicInfo xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <Title>Romance Dawn</Title>
  <Series>One Piece</Series>
  <Number>1</Number>
  <Summary>Luffy begins his grand pirate journey.</Summary>
  <PageCount>54</PageCount>
  <Manga>YesAndRightToLeft</Manga>
</ComicInfo>"#;

        let meta = parse_comic_info_xml(xml);
        assert_eq!(meta.title.as_deref(), Some("Romance Dawn"));
        assert_eq!(meta.series.as_deref(), Some("One Piece"));
        assert_eq!(meta.number.as_deref(), Some("1"));
        assert_eq!(
            meta.summary.as_deref(),
            Some("Luffy begins his grand pirate journey.")
        );
        assert_eq!(meta.page_count, 54);
        assert!(meta.manga);
    }

    #[test]
    fn test_parse_comic_info_xml_empty_or_invalid() {
        let meta = parse_comic_info_xml("<invalid xml");
        assert_eq!(meta, ComicMetadata::default());
    }

    #[test]
    fn test_parse_comic_info_xml_entities_and_cdata() {
        let xml = r#"<?xml version="1.0"?>
<ComicInfo>
  <Title>Tom &amp; Jerry: &quot;Classic&quot;</Title>
  <Summary><![CDATA[Raw <summary> & notes]]></Summary>
</ComicInfo>"#;
        let meta = parse_comic_info_xml(xml);
        assert_eq!(meta.title.as_deref(), Some("Tom & Jerry: \"Classic\""));
        assert_eq!(meta.summary.as_deref(), Some("Raw <summary> & notes"));
    }
}
