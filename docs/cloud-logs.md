# Cloud logs

Open **Cloud logs** in the sidebar. Choose your Google Cloud projects on first use. Both tabs use the projects, environment, services and time range you choose.

- **What broke after a deploy?** In **Error Reporting**, compare the first occurrence of a group with the deploy markers on its chart. Check the service and revision before drawing conclusions. **New** and **Back again** reflect Google's history across environments.
- **Which request failed?** In **Logs Explorer**, enter a request ID or customer name. Choose **ERROR+** for errors and more severe entries. Select a result to inspect its **Payload**.
- **Why did it fail?** Ask a question in the error group or in the Explorer search box. In **Auto**, check whether the button says **Search** or **Ask Claude** before pressing Enter. **Search only** always looks for the words you typed. **Ask Claude** reads a fresh sample of recent logs matching your filters. Your question includes the IDs of selected entries. Older entries may fall outside the sample.

## Where actions moved

| Before the Cloud logs update | Where to find it now |
| --- | --- |
| More > Logs, local server logs | Open **Cloud logs** for cloud projects. The **Logs** panel in a session still shows local servers. |
| Project setup, recent and starred projects | Open the project picker to switch projects, star one or browse **Recent**, **Starred** and **All**. |
| Edit envs, share views | Open **Query library** and the **Logs menu** beside **Saved views** to edit environments or import and export views as YAML. |
| Environment, services, time range, Your services only | Use the shared filters above either tab. In **Error Reporting**, use **Refresh** or **Cancel**. In **Logs Explorer**, choose **Try again** after a failed read. |
| Sort errors, New only, incidents, likely origin, Summarise | In **Error Reporting**, sort by count, rise or newest. Use **New only** to narrow the list or **Summarise** for the range. Incident headings explain links between groups. |
| Inspect a group | Select a group to see timing, deploys, counts, stack, message variants, context, related errors and occurrences. Identical neighbours fold together. Use **Load older** to go further back. |
| Open all in Explorer, filter by a context value | Use **View in Logs Explorer** for the group or choose a context value to narrow the search. **Back to error** restores the group, filters and conversation. |
| Copy error, open Google | The group's **Copy** menu includes summary, query and Cloud Console link. **Open in Cloud Console** opens the group directly. |
| Ask about this, add entries to Claude | Ask and follow up in the group. In Explorer select one or more entries, then **Explain selection**. Review or edit the question before submitting it. |
| Edit or generate a query | **Show query** opens the Logging editor with field and value suggestions. **Write query** drafts a filter from your words and waits for **Run**. Press `/` to focus search or the open editor, and Cmd+Enter to run the editor's query. |
| Saved views and metric views | Use **Save as view** in Explorer. **Query library** in either tab has saved views, views from metrics, suggestions and the last five distinct searches in this window for these projects. Recent searches use the current filters for services and time. |
| Include, exclude or pin a field | Search **Fields**, expand **More fields**, add or exclude a value, or choose **Show as column** for up to two fields. Remove a filter chip to undo it. |
| Service and severity counts, histogram, deploys | Check **Fields** and **Timeline** in Explorer. Look at the labels to see whether counts cover the range or only loaded entries. |
| Inspect, filter or copy a result | Expand repeats and long messages. Select an entry for **Show matching**, **Hide matching**, **Copy** and **Payload**. Use **Load older** for earlier entries. |
| Ask history, quick prompts and citations | Reopen a conversation from **Query library** under **Asks**. In the Claude panel, use quick prompts, follow citations, apply or copy a suggested query, or run or save a query from the answer. |
| Fix or continue in a session | Choose **Fix in session** on a group, selected entry or answer. Pick a code project if prompted. **Open in a session** continues the conversation. Production confirmations, masking settings and session guardrails still apply. |
