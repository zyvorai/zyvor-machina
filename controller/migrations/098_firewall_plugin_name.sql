-- The built-in firewall plugin is now called "Firewall". The slug is unchanged.
UPDATE platform_plugins SET name = 'Firewall' WHERE slug = 'zeus-firewall' AND name = 'Zeus Firewall';
