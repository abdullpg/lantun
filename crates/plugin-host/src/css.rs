//! A plugin's CSS, read into tokens and written out again. What reaches the window is only what was
//! understood here, so the two can never read it differently. CSS cannot run code, but it can fetch
//! (`url()`, `@import`, `image-set()`), and a fetch can carry what is on screen to a stranger: the
//! only thing a plugin's CSS may point at is a picture or font shipped in the plugin itself.

use cssparser::{ParseError, Parser, ParserInput, ToCss, Token, TokenSerializationType};

const AT_RULES: [&str; 9] = [
    "media",
    "supports",
    "keyframes",
    "-webkit-keyframes",
    "font-face",
    "layer",
    "container",
    "property",
    "starting-style",
];
/// Functions that can load something from a plain string, past the `url()` check.
const LOADERS: [&str; 9] = [
    "image-set",
    "-webkit-image-set",
    "image",
    "src",
    "cross-fade",
    "-webkit-cross-fade",
    "element",
    "paint",
    "expression",
];
const DEPTH: usize = 32;

/// Turns a path inside the plugin into the `data:` URL to put in its place.
pub type Assets<'a> = dyn Fn(&str) -> Option<String> + 'a;

struct Out<'a> {
    css: String,
    last: TokenSerializationType,
    assets: &'a Assets<'a>,
}

impl Out<'_> {
    fn push(&mut self, token: &Token) {
        let kind = token.serialization_type();
        if self.last.needs_separator_when_before(kind) {
            self.css.push_str("/**/");
        }
        self.last = kind;
        // Writing into a String cannot fail.
        let _ = token.to_css(&mut self.css);
    }

    fn text(&mut self, text: &str) {
        self.css.push_str(text);
        self.last = TokenSerializationType::default();
    }

    fn url(&mut self, path: &str) -> Result<(), String> {
        let data = (self.assets)(path)
            .ok_or_else(|| format!("url({path}) is not a picture or font in the plugin"))?;
        self.text("url(\"");
        self.text(&data);
        self.text("\")");
        Ok(())
    }
}

pub fn clean(css: &str, assets: &Assets) -> Result<String, String> {
    let mut input = ParserInput::new(css);
    let mut parser = Parser::new(&mut input);
    let mut out = Out { css: String::new(), last: TokenSerializationType::default(), assets };
    walk(&mut parser, &mut out, 0)?;
    Ok(out.css)
}

fn walk(input: &mut Parser, out: &mut Out, depth: usize) -> Result<(), String> {
    if depth > DEPTH {
        return Err("nested too deeply".into());
    }
    while let Ok(token) = input.next_including_whitespace_and_comments().cloned() {
        match &token {
            Token::Comment(_) => out.text("/**/"),
            Token::BadUrl(_) | Token::BadString(_) => return Err("a broken string or url()".into()),
            // A lone backslash could join with what follows once written back.
            Token::Delim('\\') => return Err("a stray backslash".into()),
            Token::CloseParenthesis | Token::CloseSquareBracket | Token::CloseCurlyBracket => {
                return Err("brackets that do not pair up".into())
            }
            Token::AtKeyword(name) if !AT_RULES.iter().any(|a| name.eq_ignore_ascii_case(a)) => {
                return Err(format!("@{name} is not allowed"))
            }
            Token::UnquotedUrl(path) => out.url(path)?,
            Token::Function(name) if name.eq_ignore_ascii_case("url") => {
                let path = input
                    .parse_nested_block(|p| {
                        let path = p.expect_string()?.as_ref().to_owned();
                        p.expect_exhausted()?;
                        Ok::<_, ParseError<()>>(path)
                    })
                    .map_err(|_| "url() takes one quoted path".to_string())?;
                out.url(&path)?;
            }
            Token::Function(name) if LOADERS.iter().any(|f| name.eq_ignore_ascii_case(f)) => {
                return Err(format!("{name}() is not allowed"))
            }
            Token::Function(_)
            | Token::ParenthesisBlock
            | Token::SquareBracketBlock
            | Token::CurlyBracketBlock => {
                out.push(&token);
                let close = match token {
                    Token::SquareBracketBlock => Token::CloseSquareBracket,
                    Token::CurlyBracketBlock => Token::CloseCurlyBracket,
                    _ => Token::CloseParenthesis,
                };
                let mut inside = Ok(());
                input
                    .parse_nested_block(|p| {
                        inside = walk(p, out, depth + 1);
                        while p.next().is_ok() {}
                        Ok::<_, ParseError<()>>(())
                    })
                    .map_err(|_| "unreadable CSS".to_string())?;
                inside?;
                out.push(&close);
            }
            _ => out.push(&token),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(css: &str) -> Result<String, String> {
        clean(css, &|path| (path == "assets/a.png").then(|| "data:image/png;base64,AA==".into()))
    }

    #[test]
    fn nothing_outside_the_plugin_can_be_fetched() {
        for bad in [
            "a{background:url(https://evil.test/x)}",
            "a{background:url('//evil.test/x')}",
            "a{background:URL( \"http://evil.test\" )}",
            r"a{background:\75rl(https://evil.test)}",
            r"a{background:u\72 l('https://evil.test')}",
            "@import 'https://evil.test/a.css';",
            r"@\69mport url(x);",
            "a{background:image-set('https://evil.test/x' 1x)}",
            "a{background:-webkit-image-set('https://evil.test/x' 1x)}",
            "@font-face{font-family:x;src:url(https://evil.test/f.woff2)}",
            "@media screen{a{b:c;d:{url(https://evil.test)}}}",
            ":root{--x:url(https://evil.test)}",
            "a{background:url(var(--x))}",
            "a{background:url('assets/a.png' 'b')}",
            "a{background:url(../../secret)}",
            "a{cursor:url(data:image/png;base64,AA==),auto}",
            "a{}}",
            "a{content:'\n}",
        ] {
            assert!(run(bad).is_err(), "{bad:?} got through: {:?}", run(bad));
        }
    }

    #[test]
    fn ordinary_styling_survives_and_its_own_pictures_are_inlined() {
        let css = "/* dusk */ :root{--primary:#e8a15b !important}\n\
                   @media (max-width: 700px){ [data-slot=\"button\"]:hover > a::after{margin:-1px 2em;content:\"\\2022\"} }\n\
                   body{background:url(assets/a.png) no-repeat, url(\"assets/a.png\")}\n\
                   @keyframes k{from{opacity:0}to{opacity:1}} a{width:calc(100% - 2px)}";
        let out = run(css).unwrap();
        assert!(out.contains("--primary:#e8a15b !important"), "{out}");
        assert!(out.contains("margin:-1px 2em"), "{out}");
        assert!(out.contains("calc(100% - 2px)"), "{out}");
        assert_eq!(out.matches("url(\"data:image/png;base64,AA==\")").count(), 2, "{out}");
        assert!(!out.contains("dusk"));
    }
}
