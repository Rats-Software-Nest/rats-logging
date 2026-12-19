"""Sphinx configuration for rats-logging."""

project = "rats-logging"
language = "pt_BR"
extensions = ["myst_parser"]
exclude_patterns = ["_build"]
templates_path = ["_templates"]
html_theme = "alabaster"
html_static_path = ["_static"]
html_css_files = ["rats.css"]
html_sidebars = {"**": ["about.html", "navigation.html", "searchbox.html"]}
