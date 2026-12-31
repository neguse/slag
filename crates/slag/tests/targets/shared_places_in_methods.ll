target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWStructuredBuffer<int>" = type { i32 }
%globalParams = type { [1 x i32] }
%dx.types.Handle = type { i8* }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }

@own = addrspace(3) global [2 x i32] undef, align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.flattenedThreadIdInGroup.i32(i32) #0

; Function Attrs: noduplicate nounwind
declare void @dx.op.barrier(i32, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #2

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #2

; Function Attrs: nounwind
declare i32 @dx.op.atomicBinOp.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32) #3

; Function Attrs: nounwind
declare void @dx.op.bufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8) #3

define void @compute_main() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call i32 @dx.op.flattenedThreadIdInGroup.i32(i32 96)  ; FlattenedThreadIdInGroup()
  %4 = icmp eq i32 %3, 0
  br i1 %4, label %5, label %7

; <label>:5                                       ; preds = %0
  %6 = getelementptr [2 x i32], [2 x i32] addrspace(3)* @own, i32 0, i32 1
  store i32 6, i32 addrspace(3)* %6, align 4
  br label %7

; <label>:7                                       ; preds = %5, %0
  call void @dx.op.barrier(i32 80, i32 9)  ; Barrier(barrierMode)
  %8 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %1, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %9 = extractvalue %dx.types.CBufRet.i32 %8, 0
  %10 = icmp eq i32 %9, 0
  br i1 %10, label %11, label %12

; <label>:11                                      ; preds = %7
  br label %12

; <label>:12                                      ; preds = %11, %7
  %13 = phi i32 [ 0, %7 ], [ 1, %11 ]
  %14 = phi i32 [ 2, %7 ], [ 3, %11 ]
  switch i32 %13, label %22 [
    i32 0, label %15
    i32 1, label %19
  ]

; <label>:15                                      ; preds = %12
  %16 = sub i32 0, %14
  %17 = getelementptr [2 x i32], [2 x i32] addrspace(3)* @own, i32 0, i32 1
  %18 = atomicrmw add i32 addrspace(3)* %17, i32 %16 seq_cst
  br label %23

; <label>:19                                      ; preds = %12
  %20 = getelementptr [2 x i32], [2 x i32] addrspace(3)* @own, i32 0, i32 1
  %21 = atomicrmw add i32 addrspace(3)* %20, i32 %14 seq_cst
  br label %23

; <label>:22                                      ; preds = %12
  br label %23

; <label>:23                                      ; preds = %22, %19, %15
  switch i32 %13, label %29 [
    i32 0, label %24
    i32 1, label %27
  ]

; <label>:24                                      ; preds = %23
  %25 = sub i32 0, %14
  %26 = call i32 @dx.op.atomicBinOp.i32(i32 78, %dx.types.Handle %2, i32 0, i32 2, i32 0, i32 undef, i32 %25)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  br label %30

; <label>:27                                      ; preds = %23
  %28 = call i32 @dx.op.atomicBinOp.i32(i32 78, %dx.types.Handle %2, i32 0, i32 2, i32 0, i32 undef, i32 %14)  ; AtomicBinOp(handle,atomicOp,offset0,offset1,offset2,newValue)
  br label %30

; <label>:29                                      ; preds = %23
  br label %30

; <label>:30                                      ; preds = %29, %27, %24
  call void @dx.op.barrier(i32 80, i32 9)  ; Barrier(barrierMode)
  br i1 %4, label %31, label %34

; <label>:31                                      ; preds = %30
  %32 = getelementptr [2 x i32], [2 x i32] addrspace(3)* @own, i32 0, i32 1
  %33 = load i32, i32 addrspace(3)* %32, align 4
  call void @dx.op.bufferStore.i32(i32 69, %dx.types.Handle %2, i32 0, i32 0, i32 %33, i32 undef, i32 undef, i32 undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  br label %34

; <label>:34                                      ; preds = %31, %30
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { noduplicate nounwind }
attributes #2 = { nounwind readonly }
attributes #3 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!10}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 0}
!4 = !{null, !5, !8, null}
!5 = !{!6}
!6 = !{i32 0, %"class.RWStructuredBuffer<int>"* undef, !"totals", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!7 = !{i32 1, i32 4}
!8 = !{!9}
!9 = !{i32 0, %globalParams* undef, !"globalParams", i32 0, i32 0, i32 1, i32 4, null}
!10 = !{void ()* @compute_main, !"compute_main", null, !4, !11}
!11 = !{i32 0, i64 16, i32 4, !12}
!12 = !{i32 8, i32 1, i32 1}
