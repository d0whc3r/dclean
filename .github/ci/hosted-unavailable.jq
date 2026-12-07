[ .[].jobs[] | select(.name | startswith("primary / ")) ]
| any(.conclusion == "failure")
  and all(
    (.conclusion == "success" and all(.steps[]?; .conclusion != "failure"))
    or (
      (.conclusion == "failure" or .conclusion == "skipped")
      and .status == "completed"
      and (.steps | type) == "array"
      and (.runner_id // 0) == 0
      and (.runner_name // "") == ""
      and (.steps | length) == 0
    )
  )
