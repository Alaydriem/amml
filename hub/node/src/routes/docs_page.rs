// The Scalar page that shows `/openapi.json`.
pub struct DocsPage;

impl DocsPage {
    pub fn html() -> &'static str {
        r#"<!DOCTYPE html>
<html>
<head>
    <title>AMML Hub API</title>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
</head>
<body>
    <script id="api-reference" data-url="/openapi.json"></script>
    <script src="https://cdn.jsdelivr.net/npm/@scalar/api-reference"></script>
</body>
</html>"#
    }
}
