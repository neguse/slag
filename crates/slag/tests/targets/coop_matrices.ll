target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.ByteAddressBuffer = type { i32 }
%struct.RWByteAddressBuffer = type { i32 }
%dx.types.LinAlgMatrixC9M8N8U0S1 = type { i8* }
%dx.types.LinAlgMatrixC9M8N8U2S1 = type { i8* }
%dx.types.ResBind = type { i32, i32, i32, i8 }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }
%dx.types.LinAlgMatrixC9M8N8U1S1 = type { i8* }

@tile = addrspace(3) global [256 x float] undef, align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.groupId.i32(i32, i32) #0

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgFillMatrix.mC9M8N8U2S1.f32(i32, i1, float) #1

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC9M8N8U0S1 @dx.op.linAlgFillMatrix.mC9M8N8U0S1.f32(i32, i1, float) #1

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.createHandleFromBinding(i32, %dx.types.ResBind, i32, i1) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #0

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC9M8N8U0S1 @dx.op.linAlgMatrixLoadFromDescriptor.mC9M8N8U0S1(i32, %dx.types.Handle, i32, i32, i32, i32) #1

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC9M8N8U1S1 @dx.op.linAlgMatrixLoadFromDescriptor.mC9M8N8U1S1(i32, %dx.types.Handle, i32, i32, i32, i32) #1

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgMatrixMultiplyAccumulate.mC9M8N8U2S1.mC9M8N8U0S1.mC9M8N8U1S1.mC9M8N8U2S1(i32, %dx.types.LinAlgMatrixC9M8N8U0S1, %dx.types.LinAlgMatrixC9M8N8U1S1, %dx.types.LinAlgMatrixC9M8N8U2S1) #1

; Function Attrs: nounwind
declare void @dx.op.linAlgMatrixStoreToMemory.mC9M8N8U2S1.(i32, %dx.types.LinAlgMatrixC9M8N8U2S1, float addrspace(3)*, i32, i32, i32) #1

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgMatrixLoadFromMemory.mC9M8N8U2S1.(i32, float addrspace(3)*, i32, i32, i32) #1

; Function Attrs: nounwind
declare void @dx.op.linAlgMatrixStoreToDescriptor.mC9M8N8U2S1(i32, %dx.types.LinAlgMatrixC9M8N8U2S1, %dx.types.Handle, i32, i32, i32, i32) #1

define void @run() {
  %1 = alloca [2 x %dx.types.LinAlgMatrixC9M8N8U0S1], align 4
  %2 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 0, i32 0, i32 0, i8 0 }, i32 0, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %3 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %2, %dx.types.ResourceProperties { i32 11, i32 0 })  ; AnnotateHandle(res,props)
  %4 = alloca [2 x %dx.types.LinAlgMatrixC9M8N8U0S1], align 4
  %5 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 0, i32 0, i32 0, i8 1 }, i32 0, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %6 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %5, %dx.types.ResourceProperties { i32 4107, i32 0 })  ; AnnotateHandle(res,props)
  %7 = call i32 @dx.op.groupId.i32(i32 94, i32 0)  ; GroupId(component)
  %8 = call i32 @dx.op.groupId.i32(i32 94, i32 1)  ; GroupId(component)
  %9 = call i32 @dx.op.groupId.i32(i32 94, i32 2)  ; GroupId(component)
  %10 = uitofp i32 %7 to float
  %11 = and i32 %8, 1
  %12 = call %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgFillMatrix.mC9M8N8U2S1.f32(i32 323, i1 true, float 0.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  br label %13

; <label>:13                                      ; preds = %32, %0
  %14 = phi i32 [ 0, %0 ], [ %37, %32 ]
  %15 = icmp slt i32 %14, 2
  br i1 %15, label %32, label %16

; <label>:16                                      ; preds = %13
  %17 = mul i32 64, %11
  %18 = mul i32 %17, 4
  %19 = call %dx.types.LinAlgMatrixC9M8N8U0S1 @dx.op.linAlgMatrixLoadFromDescriptor.mC9M8N8U0S1(i32 325, %dx.types.Handle %3, i32 %18, i32 32, i32 0, i32 4)  ; LinAlgMatrixLoadFromDescriptor(handle,offset,stride,layout,align)
  %20 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U0S1], [2 x %dx.types.LinAlgMatrixC9M8N8U0S1]* %1, i32 0, i32 %11
  store %dx.types.LinAlgMatrixC9M8N8U0S1 %19, %dx.types.LinAlgMatrixC9M8N8U0S1* %20, align 4
  %21 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U0S1], [2 x %dx.types.LinAlgMatrixC9M8N8U0S1]* %1, i32 0, i32 0
  %22 = load %dx.types.LinAlgMatrixC9M8N8U0S1, %dx.types.LinAlgMatrixC9M8N8U0S1* %21, align 4
  %23 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U0S1], [2 x %dx.types.LinAlgMatrixC9M8N8U0S1]* %1, i32 0, i32 1
  %24 = load %dx.types.LinAlgMatrixC9M8N8U0S1, %dx.types.LinAlgMatrixC9M8N8U0S1* %23, align 4
  %25 = call %dx.types.LinAlgMatrixC9M8N8U1S1 @dx.op.linAlgMatrixLoadFromDescriptor.mC9M8N8U1S1(i32 325, %dx.types.Handle %3, i32 1024, i32 32, i32 1, i32 16)  ; LinAlgMatrixLoadFromDescriptor(handle,offset,stride,layout,align)
  %26 = and i32 %9, 1
  %27 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U0S1], [2 x %dx.types.LinAlgMatrixC9M8N8U0S1]* %4, i32 0, i32 0
  store %dx.types.LinAlgMatrixC9M8N8U0S1 %22, %dx.types.LinAlgMatrixC9M8N8U0S1* %27, align 4
  %28 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U0S1], [2 x %dx.types.LinAlgMatrixC9M8N8U0S1]* %4, i32 0, i32 1
  store %dx.types.LinAlgMatrixC9M8N8U0S1 %24, %dx.types.LinAlgMatrixC9M8N8U0S1* %28, align 4
  %29 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U0S1], [2 x %dx.types.LinAlgMatrixC9M8N8U0S1]* %4, i32 0, i32 %26
  %30 = load %dx.types.LinAlgMatrixC9M8N8U0S1, %dx.types.LinAlgMatrixC9M8N8U0S1* %29, align 4
  %31 = call %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgMatrixMultiplyAccumulate.mC9M8N8U2S1.mC9M8N8U0S1.mC9M8N8U1S1.mC9M8N8U2S1(i32 322, %dx.types.LinAlgMatrixC9M8N8U0S1 %30, %dx.types.LinAlgMatrixC9M8N8U1S1 %25, %dx.types.LinAlgMatrixC9M8N8U2S1 %12)  ; LinAlgMatrixMultiplyAccumulate(matrixA,matrixB,matrixC)
  br label %38

; <label>:32                                      ; preds = %13
  %33 = sitofp i32 %14 to float
  %34 = fadd fast float %10, %33
  %35 = call %dx.types.LinAlgMatrixC9M8N8U0S1 @dx.op.linAlgFillMatrix.mC9M8N8U0S1.f32(i32 323, i1 true, float %34)  ; LinAlgFillMatrix(isInputSigned,value)
  %36 = getelementptr [2 x %dx.types.LinAlgMatrixC9M8N8U0S1], [2 x %dx.types.LinAlgMatrixC9M8N8U0S1]* %1, i32 0, i32 %14
  store %dx.types.LinAlgMatrixC9M8N8U0S1 %35, %dx.types.LinAlgMatrixC9M8N8U0S1* %36, align 4
  %37 = add i32 %14, 1
  br label %13

; <label>:38                                      ; preds = %44, %16
  %39 = phi %dx.types.LinAlgMatrixC9M8N8U2S1 [ %31, %16 ], [ %45, %44 ]
  %40 = phi i32 [ 0, %16 ], [ %46, %44 ]
  %41 = icmp ult i32 %40, %8
  br i1 %41, label %44, label %42

; <label>:42                                      ; preds = %38
  %43 = fcmp ogt float %10, 3.000000e+00
  br i1 %43, label %47, label %48

; <label>:44                                      ; preds = %38
  %45 = call %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgMatrixMultiplyAccumulate.mC9M8N8U2S1.mC9M8N8U0S1.mC9M8N8U1S1.mC9M8N8U2S1(i32 322, %dx.types.LinAlgMatrixC9M8N8U0S1 %24, %dx.types.LinAlgMatrixC9M8N8U1S1 %25, %dx.types.LinAlgMatrixC9M8N8U2S1 %39)  ; LinAlgMatrixMultiplyAccumulate(matrixA,matrixB,matrixC)
  %46 = add i32 %40, 1
  br label %38

; <label>:47                                      ; preds = %42
  br label %48

; <label>:48                                      ; preds = %47, %42
  %49 = phi %dx.types.LinAlgMatrixC9M8N8U2S1 [ %31, %42 ], [ %39, %47 ]
  %50 = getelementptr [256 x float], [256 x float] addrspace(3)* @tile, i32 0, i32 0
  call void @dx.op.linAlgMatrixStoreToMemory.mC9M8N8U2S1.(i32 332, %dx.types.LinAlgMatrixC9M8N8U2S1 %49, float addrspace(3)* %50, i32 %7, i32 8, i32 0)  ; LinAlgMatrixStoreToMemory(matrix,memory,offset,stride,layout)
  %51 = call %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgMatrixLoadFromMemory.mC9M8N8U2S1.(i32 326, float addrspace(3)* %50, i32 64, i32 8, i32 0)  ; LinAlgMatrixLoadFromMemory(memory,offset,stride,layout)
  call void @dx.op.linAlgMatrixStoreToDescriptor.mC9M8N8U2S1(i32 331, %dx.types.LinAlgMatrixC9M8N8U2S1 %51, %dx.types.Handle %6, i32 256, i32 32, i32 1, i32 16)  ; LinAlgMatrixStoreToDescriptor(matrix,handle,offset,stride,layout,align)
  %52 = mul i32 %7, 4
  call void @dx.op.linAlgMatrixStoreToDescriptor.mC9M8N8U2S1(i32 331, %dx.types.LinAlgMatrixC9M8N8U2S1 %51, %dx.types.Handle %6, i32 %52, i32 32, i32 1, i32 4)  ; LinAlgMatrixStoreToDescriptor(matrix,handle,offset,stride,layout,align)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }

!dx.targetTypes = !{!0, !1, !2}
!llvm.ident = !{!3}
!dx.version = !{!4}
!dx.valver = !{!4}
!dx.shaderModel = !{!5}
!dx.resources = !{!6}
!dx.entryPoints = !{!11}

!0 = !{%dx.types.LinAlgMatrixC9M8N8U0S1 undef, i32 9, i32 8, i32 8, i32 0, i32 1}
!1 = !{%dx.types.LinAlgMatrixC9M8N8U2S1 undef, i32 9, i32 8, i32 8, i32 2, i32 1}
!2 = !{%dx.types.LinAlgMatrixC9M8N8U1S1 undef, i32 9, i32 8, i32 8, i32 1, i32 1}
!3 = !{!"slag"}
!4 = !{i32 1, i32 10}
!5 = !{!"cs", i32 6, i32 10}
!6 = !{!7, !9, null, null}
!7 = !{!8}
!8 = !{i32 0, %struct.ByteAddressBuffer* undef, !"given", i32 0, i32 0, i32 1, i32 11, i32 0, null}
!9 = !{!10}
!10 = !{i32 0, %struct.RWByteAddressBuffer* undef, !"found", i32 0, i32 0, i32 1, i32 11, i1 false, i1 false, i1 false, null}
!11 = !{void ()* @run, !"run", null, !6, !12}
!12 = !{i32 0, i64 2207613190160, i32 4, !13}
!13 = !{i32 32, i32 1, i32 1}
