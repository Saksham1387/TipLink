-- Make public_key optional
ALTER TABLE users ALTER COLUMN public_key DROP NOT NULL;
