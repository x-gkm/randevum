"""Browser smoke test for a running Randevum server.

Drives the real UI in headless Chromium: sign-in, doctors, patients, booking,
the double-booking guard, status changes, search and sign-out. Every run uses
fresh names, so it can be repeated against the same database.

    nix develop .#e2e -c python e2e/smoke.py

Environment: RANDEVUM_URL (default http://127.0.0.1:3000), E2E_USERNAME
(default admin), E2E_PASSWORD (required), E2E_SCREENSHOTS (optional dir).
"""

import datetime
import os
import sys
import time

from playwright.sync_api import expect, sync_playwright

BASE = os.environ.get("RANDEVUM_URL", "http://127.0.0.1:3000").rstrip("/")
USERNAME = os.environ.get("E2E_USERNAME", "admin")
PASSWORD = os.environ.get("E2E_PASSWORD") or sys.exit("set E2E_PASSWORD")
SHOTS = os.environ.get("E2E_SCREENSHOTS")

RUN = str(int(time.time()))[-6:]
DOCTOR = f"Dr. Zeynep Kaya {RUN}"
FIRST, LAST = "Mehmet", f"Şahin{RUN}"
TODAY = datetime.date.today().isoformat()


def shot(page, name):
    if SHOTS:
        os.makedirs(SHOTS, exist_ok=True)
        page.screenshot(path=os.path.join(SHOTS, f"{name}.png"))


def main():
    errors = []
    with sync_playwright() as p:
        browser = p.chromium.launch()
        page = browser.new_page(viewport={"width": 1280, "height": 860})
        page.on("pageerror", lambda e: errors.append(str(e)))
        expect.set_options(timeout=8000)
        nav = page.locator(".sidebar")

        # Signed-out users are sent to the login page.
        page.goto(BASE + "/patients")
        expect(page).to_have_url(BASE + "/login")
        page.fill("input[autocomplete=username]", USERNAME)
        page.fill("input[type=password]", "definitely-wrong")
        page.click("button[type=submit]")
        expect(page.locator(".alert.error")).to_contain_text("Invalid username or password")
        page.fill("input[type=password]", PASSWORD)
        page.click("button[type=submit]")
        expect(page.locator("h1")).to_contain_text("Hello")
        shot(page, "01-dashboard")

        # The session token is not reachable from page scripts.
        assert "randevum_session" not in page.evaluate("document.cookie"), "cookie is not HttpOnly"
        assert page.evaluate("localStorage.length") == 0, "nothing should be in localStorage"

        nav.get_by_text("Doctors").click()
        page.click("text=Add doctor")
        page.get_by_label("Full name").fill(DOCTOR)
        page.get_by_label("Specialty").fill("Dermatology")
        page.click("button:has-text('Save')")
        expect(page.locator("td", has_text=DOCTOR)).to_be_visible()

        nav.get_by_text("Patients").click()
        page.click("text=New patient")
        page.get_by_label("First name").fill(FIRST)
        page.get_by_label("Last name").fill(LAST)
        page.get_by_label("Date of birth").fill("1990-07-15")
        page.get_by_label("Phone").fill("0532 000 1122")
        page.get_by_label("Notes").fill("Penicillin allergy")
        page.click("button:has-text('Save')")
        expect(page.locator("h1")).to_have_text(f"{FIRST} {LAST}")

        # Book from the patient page: the patient is pre-filled.
        page.click("text=Book appointment")
        expect(page.locator(".picked")).to_contain_text(LAST)
        page.get_by_label("Doctor").select_option(label=f"{DOCTOR} — Dermatology")
        page.get_by_label("Date").fill(TODAY)
        page.get_by_label("Start time").fill("14:00")
        page.get_by_label("Reason for visit").fill(f"Rash {RUN}")
        page.click("button:has-text('Save')")
        expect(page).to_have_url(f"{BASE}/appointments?date={TODAY}")
        row = page.locator("tr", has_text=f"Rash {RUN}")
        expect(row).to_be_visible()

        # Overlapping booking for the same doctor is refused.
        page.click("text=Book appointment")
        page.get_by_label("Patient").fill(LAST.lower())
        page.click(".picker-results button")
        page.get_by_label("Doctor").select_option(label=f"{DOCTOR} — Dermatology")
        page.get_by_label("Start time").fill("14:15")
        page.click("button:has-text('Save')")
        expect(page.locator(".alert.error")).to_contain_text("overlaps")
        shot(page, "02-overlap")
        page.click("button:has-text('Cancel')")

        row.locator("button:has-text('Done')").click()
        expect(row.locator(".badge")).to_have_text("Completed")

        # Search is case-insensitive for non-ASCII letters too.
        nav.get_by_text("Patients").click()
        page.fill("input.search", LAST.lower())
        expect(page.locator("tbody tr")).to_have_count(1)
        page.click(f"text={LAST}, {FIRST}")
        expect(page.locator("tr", has_text=f"Rash {RUN}")).to_be_visible()
        shot(page, "03-patient")

        # A reload restores the session from the cookie; sign-out ends it.
        page.reload()
        expect(page.locator("h1")).to_have_text(f"{FIRST} {LAST}")
        page.click("text=Sign out")
        expect(page).to_have_url(BASE + "/login")
        page.goto(BASE + "/")
        expect(page).to_have_url(BASE + "/login")
        browser.close()

    if errors:
        sys.exit(f"page errors: {errors}")
    print("E2E OK")


if __name__ == "__main__":
    main()
