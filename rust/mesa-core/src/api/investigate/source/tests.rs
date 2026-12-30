use super::{Found, scan};
use std::time::{Duration, Instant};

fn read(file: &str, text: &str) -> Vec<Found> {
    scan(
        file,
        text,
        "post",
        &|route| route == "/v1/orders",
        Instant::now() + Duration::from_secs(4),
    )
    .unwrap()
}

/// The one request of `text`: its status, and whether its test is skipped.
fn one(file: &str, text: &str) -> (Option<u16>, bool) {
    let found = read(file, text);
    assert_eq!(found.len(), 1, "{found:?} in {text}");
    (found[0].status, found[0].skipped)
}

const ACTIVE: (Option<u16>, bool) = (Some(422), false);
const UNKNOWN: (Option<u16>, bool) = (None, false);

#[test]
fn reads_the_status_a_script_asserts_after_its_request() {
    for text in [
        "api.post('/v1/orders').send({ quantity: 0 }).expect(422);",
        "it('x', () => api.post('/v1/orders')\n  .send(a)\n  .set('N', '\\'; .expect(403)')\n  .expect(422))",
        "it('x', async () => {\n const res = await api.post('/v1/orders').send({ quantity: 0 });\n expect(res.status).toBe(422);\n});",
        "const { status, body } = await api.post('/v1/orders')\nexpect(body.id).toBe(201)\nexpect(status).toEqual(422)",
        "const { status: code } = await api.post<Order>(`${base}/v1/orders?x=1`); expect(code).toBe(422)",
        "const res: Response = await fetch('/v1/orders', { method: 'POST', body });\nexpect(res.status).toBe(422);",
        "const res = await fetch(base + '/v1/orders', {\n  method: 'POST',\n  body: JSON.stringify({ quantity: 0 }),\n});\nconst data = await res.json();\nexpect(data.status).toBe(500);\nassert.strictEqual(res.status, 422);",
        "const res = await app.inject({ method: 'POST', url: '/v1/orders' }); t.is(res.statusCode, 422)",
        "const res = await app.fetch(new Request('http://x/v1/orders', { method: 'POST' })); expect(res.status).toBe(422)",
        "const req = new Request('http://x/v1/orders', { method: 'POST' });\nconst res = await handler(req);\nexpect(res.status).toBe(422)",
        "expect((await api.post('/v1/orders')).status).toBe(422)",
        "api.post('/v1/orders').then((res) => { expect(res.status).toBe(422); });",
        "api.post('/v1/orders').end((err, res) => { expect(res).to.have.status(422); });",
        "const res = await api.post('/v1/orders'); expect(res).toMatchObject({ status: 422 });",
        "const res = await api.post('/v1/orders'); const { status } = res; expect(status).toBe(422);",
        "const res = await api.post('/v1/orders'); if (res.status !== 422) throw new Error('x');",
    ] {
        assert_eq!(one("orders.test.ts", text), ACTIVE, "{text}");
    }
}

#[test]
fn reads_the_status_pytest_and_go_assert() {
    for text in [
        "def test_bad(client):\n    r = client.post('/v1/orders', json={'quantity': 0})\n    assert r.status_code == 422, r.text\n",
        "def test_bad(self):\n    self.r = self.client.post('/v1/orders')\n    self.assertEqual(self.r.status_code, status.HTTP_422_UNPROCESSABLE_ENTITY)\n",
        "async def test_bad():\n    async with session.post(f'{base}/v1/orders') as r:\n        assert r.status == 422\n",
        "def test_bad():\n    with TestClient(app) as client:\n        r = client.post(\n            '/v1/orders',\n        )\n    assert r.status_code == HTTPStatus.UNPROCESSABLE_ENTITY\n",
        "def test_bad(client):\n    assert client.post('/v1/orders').status_code == 422\n",
    ] {
        assert_eq!(one("test_orders.py", text), ACTIVE, "{text}");
    }
    let go = |body: &str| format!("func TestBad(t *testing.T) {{\n{body}\n}}\n");
    for body in [
        "req := httptest.NewRequest(http.MethodPost, \"/v1/orders\", strings.NewReader(`{\"q\":0}`))\nw := httptest.NewRecorder()\nrouter.ServeHTTP(w, req)\nassert.Equal(t, http.StatusUnprocessableEntity, w.Code)",
        "req, err := http.NewRequest(\"POST\", srv.URL+\"/v1/orders\", nil)\nif err != nil {\n t.Fatal(err)\n}\nrr := httptest.NewRecorder()\nhandler.ServeHTTP(rr, req)\nif status := rr.Code; status != 422 {\n t.Errorf(\"got %v\", status)\n}",
        "resp, err := http.Post(srv.URL+\"/v1/orders\", \"application/json\", nil)\nrequire.NoError(t, err)\nif resp.StatusCode != 422 {\n t.Fatal(resp.StatusCode)\n}",
        "w := httptest.NewRecorder()\nh.ServeHTTP(w, httptest.NewRequest(\"POST\", \"/v1/orders\", nil))\nres := w.Result()\nassert.Equal(t, 422, res.StatusCode)",
    ] {
        assert_eq!(one("orders_test.go", &go(body)), ACTIVE, "{body}");
    }
}

#[test]
fn keeps_an_assertion_with_its_own_request() {
    for text in [
        // The next request takes the name, or the assertion reads something else.
        "let res = await api.post('/v1/orders'); res = await api.post('/other'); expect(res.status).toBe(422);",
        "const a = await api.post('/v1/orders'); const b = await api.post('/other'); expect(b.status).toBe(422);",
        "api.post('/v1/orders'); api.post('/other')\n  .expect(422);",
        "const res = await api.post('/v1/orders'); expect(total).toBe(422);",
        "const res = await api.post('/v1/orders'); expect(res.body.status).toBe(422);",
        "it('a', async () => { const res = await api.post('/v1/orders'); });\nit('b', async () => { const res = await api.get('/x'); expect(res.status).toBe(422); });",
        // What it does not require is no evidence.
        "const res = await api.post('/v1/orders'); expect(res.status).not.toBe(422);",
        "const res = await api.post('/v1/orders'); expect(res.status).toBeLessThan(500);",
        "const res = await api.post('/v1/orders'); expect([400, 422]).toContain(res.status);",
        "const res = await api.post('/v1/orders'); if (res.status === 422) throw new Error('x');",
        "const res = await api.post('/v1/orders'); // expect(res.status).toBe(422);",
        "const res = await api.post('/v1/orders'); log('expect(res.status).toBe(422)');",
    ] {
        assert_eq!(one("orders.test.js", text), UNKNOWN, "{text}");
    }
    let recorder = "func TestBad(t *testing.T) {\n a := httptest.NewRequest(\"POST\", \"/v1/orders\", nil)\n b := httptest.NewRequest(\"POST\", \"/other\", nil)\n w := httptest.NewRecorder()\n r.ServeHTTP(w, a)\n w = httptest.NewRecorder()\n r.ServeHTTP(w, b)\n assert.Equal(t, 422, w.Code)\n}";
    assert_eq!(one("orders_test.go", recorder), UNKNOWN);
    let two = "const ok = await api.post('/v1/orders');\nconst bad = await api.post('/v1/orders');\nexpect(bad.status).toBe(422);\nexpect(ok.status).toBe(201);";
    let found = read("orders.test.js", two);
    let read: Vec<_> = found.iter().map(|hit| (hit.line, hit.status)).collect();
    assert_eq!(read, [(1, Some(201)), (2, Some(422))]);
}

#[test]
fn leaves_out_comments_and_marks_skipped_tests() {
    for (file, text) in [
        (
            "a.test.js",
            "setup(); // api.post('/v1/orders').expect(422)",
        ),
        (
            "a.test.js",
            "/* it('x', () =>\n api.post('/v1/orders').expect(422)) */",
        ),
        (
            "a.test.js",
            "it('calls', () => { expect(send).toHaveBeenCalledWith('/v1/orders', { method: 'POST' }); });",
        ),
        (
            "a.test.js",
            "fetch('/v1/orders', options); fetch('/v1/orders');",
        ),
        (
            "test_a.py",
            "x = 1  # client.post('/v1/orders').status_code == 422\n",
        ),
        (
            "test_a.py",
            "\"\"\"\nassert client.post('/v1/orders').status_code == 422\n\"\"\"\n",
        ),
        ("a_test.go", "var a = 1 // http.Post(\"/v1/orders\")\n"),
    ] {
        assert_eq!(read(file, text), [], "{text}");
    }
    let test = "api.post('/v1/orders').expect(422)";
    for text in [
        format!("it.skip('x', () => {test});"),
        format!("xit('x', () => {test});"),
        format!("describe.skip('x', () => {{\n it('y', () => {test});\n}});"),
        format!("it.skip.each([1])('x', () => {test});"),
        format!("test.failing('x', () => {test});"),
        format!("test('x', {{ skip: 'later' }}, () => {test});"),
        format!("it('x', function () {{ this.skip(); return {test}; }});"),
    ] {
        assert_eq!(one("a.test.js", &text), (Some(422), true), "{text}");
    }
    for text in [
        format!("it.skip('x', () => {{}});\nit('y', () => {test});"),
        format!("it.skip('x', later);\nit('y', () => {test});"),
        format!("it('x', function () {{ if (slow) {{ this.skip(); }} return {test}; }});"),
        format!("test('x', {{ skip: false }}, () => {test});"),
        format!("const url = /['\"]/;\nit('y', () => {test});"),
    ] {
        assert_eq!(one("a.test.js", &text), ACTIVE, "{text}");
    }
    let python = "def test_bad(client):\n    r = client.post('/v1/orders')\n    assert r.status_code == 422\n";
    for before in [
        "@pytest.mark.skip(reason='x')\n",
        "@pytest.mark.xfail\n",
        "pytestmark = pytest.mark.skip\n",
    ] {
        assert_eq!(
            one("test_a.py", &format!("{before}{python}")),
            (Some(422), true),
            "{before}"
        );
    }
    for before in [
        "@pytest.mark.skip\ndef test_a():\n    pass\n\n",
        "@pytest.mark.skipif(old, reason='x')\n",
    ] {
        assert_eq!(
            one("test_a.py", &format!("{before}{python}")),
            ACTIVE,
            "{before}"
        );
    }
    let go = |skip: &str| {
        format!(
            "func TestBad(t *testing.T) {{\n{skip}\n resp, _ := http.Post(\"/v1/orders\", \"\", nil)\n assert.Equal(t, 422, resp.StatusCode)\n}}"
        )
    };
    assert_eq!(
        one("a_test.go", &go("t.Skip(\"later\")")),
        (Some(422), true)
    );
    assert_eq!(
        one("a_test.go", &go("if testing.Short() {\n t.Skip()\n}")),
        ACTIVE
    );
    let java = "class OrdersTest {\n @Disabled\n @Test void bad() {\n  mvc.perform(post(\"/v1/orders\").content(json)).andExpect(status().isUnprocessableEntity());\n }\n}";
    assert_eq!(one("OrdersTest.java", java), (Some(422), true));
    assert_eq!(
        one("OrdersTest.java", &java.replace("@Disabled", "")),
        ACTIVE
    );
}

#[test]
fn repository_match_does_not_borrow_evidence() {
    for text in [
        "api.post('/v1/orders').then(res => { log(res); }); api.post('/other').then(res => { expect(res.status).toBe(422); });",
        "api.post('/v1/orders').then(res => { const alias = res; }); expect(alias.status).toBe(422);",
        "const [a, b] = await Promise.all([api.post('/v1/orders'), api.post('/other')]); expect(b.status).toBe(422);",
        "const r = await api.post('/v1/orders'); expect(r.status).toBe(expected || 422);",
        "const r = await api.post('/v1/orders'); assert.equal(r.status, expected, 422);",
    ] {
        assert_eq!(one("orders.test.ts", text), UNKNOWN, "{text}");
    }
    assert_eq!(
        one(
            "orders_test.go",
            "resp, err := http.Post(\"/v1/orders\", body)\nassert.Equal(t, http.StatusUnprocessableEntity, resp.StatusCode)"
        ),
        ACTIVE
    );
    assert_eq!(
        one(
            "orders_test.go",
            "resp, err := http.Post(\"/v1/orders\", body)\nif status := resp.StatusCode; status != 422 { t.Fatal(status) }"
        ),
        ACTIVE
    );
    let pytest =
        "r = client.post('/v1/orders')\nassert r.status_code == expected and len(r.content) == 422";
    assert_eq!(one("test_orders.py", pytest), UNKNOWN);
    assert_eq!(
        one("test_orders.py", &pytest.replace("expected", "201")),
        (Some(201), false)
    );
    let fetch = "const r = await fetch(new Request('/v1/orders', { method: 'POST' })); expect(r.status).toBe(422);";
    assert_eq!(one("orders.test.ts", fetch), ACTIVE);
    let deadline = Instant::now() + Duration::from_secs(4);
    assert_eq!(
        scan("orders.test.ts", fetch, "get", &|_| true, deadline),
        Some(vec![])
    );
    assert!(read("orders.test.ts", "app.inject({ method: 'POST', url:").is_empty());
    assert!(scan("orders.test.ts", fetch, "post", &|_| true, Instant::now()).is_none());
    for text in [
        "api.post('/v1/orders').then(res => { expect(res.status).toBe(422); });",
        "const r = await api.post('/v1/orders'); expect(r.status).toBe(422);",
    ] {
        assert_eq!(one("orders.test.ts", text), ACTIVE);
    }
}
