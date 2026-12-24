"""Dependency-free structural check; not a Rust compiler or SQL engine."""
import re
from pathlib import Path
root = Path(__file__).resolve().parents[1]
migrations = sorted((root / "backend/migrations").glob("*.sql"))
sql = "\n".join(p.read_text() for p in migrations)
tables = re.findall(r"CREATE TABLE\s+(\w+)", sql, re.I)
expected = {"users", "sessions", "doctors", "patients", "appointments", "departments",
            "medical_records", "prescriptions", "prescription_items", "payments"}
assert len(tables) == 10 and set(tables) == expected, tables
original_roles = re.search(r"CREATE TYPE user_role AS ENUM \((.*?)\)", sql).group(1)
roles = set(re.findall(r"'(\w+)'", original_roles))
for old, new in re.findall(r"ALTER TYPE user_role RENAME VALUE '(\w+)' TO '(\w+)'", sql):
    roles.remove(old)
    roles.add(new)
roles.update(re.findall(r"ALTER TYPE user_role ADD VALUE '(\w+)'", sql))
assert roles == {"admin", "doctor", "nurse", "receptionist", "accountant", "patient"}
shared = (root / "shared/src/lib.rs").read_text()
for name in roles:
    assert f'"{name}"' in shared
assert "Role::Staff" not in "\n".join(p.read_text() for p in root.rglob("*.rs"))
for module in ["patients", "appointments", "doctors", "dashboard"]:
    route = (root / f"backend/src/routes/{module}.rs").read_text()
    assert "with_front_desk" in route and "with_auth" not in route, module
assert "mod clinic;" in (root / "backend/src/routes/mod.rs").read_text()
assert "pub mod clinic;" in (root / "frontend/src/pages/mod.rs").read_text()
assert (root / "frontend/src/pages/clinic.rs").exists()
print("PASS: 10 declared tables, 6 role labels, legacy route guards, module wiring.")
print("This check does not compile Rust, run migrations, or test live authorization.")
